mod offline;
mod support;
use loushang::{
    agent::{Exit, Failure},
    ai::{Cancellation, Catalog},
    harness::{
        Action, Binding, Entry, Session,
        governance::{
            Interaction, Run, Start,
            approval::{Answer, Review, Right},
        },
        managed::{Access, Control, Managed},
        tools::Registration,
    },
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use support::{Archive, prepare};

#[derive(Default, Clone, Copy)]
enum Fault {
    #[default]
    None,
    Detach,
    Replace,
    OpenTwice,
}

#[derive(Default)]
struct Host {
    fault: Fault,
    deny: Option<Right>,
    refuse: bool,
    delivered: Vec<Entry>,
    bodies: Vec<(String, serde_json::Value)>,
    stale: Option<Answer>,
    revoke: bool,
    change: Option<Arc<AtomicBool>>,
    expire: bool,
    cancel: Option<Arc<Cancellation>>,
    after: Option<Arc<AtomicU64>>,
}

#[async_trait::async_trait]
impl Interaction for Host {
    fn verify(&self) -> Result<(), Failure> {
        if self.delivered.is_empty() || !matches!(self.fault, Fault::Replace) {
            Ok(())
        } else {
            Err(Failure::Policy)
        }
    }
    fn committed(&mut self, e: &Entry) {
        if matches!(e.action, Action::Decide { approve: true, .. })
            && let Some(id) = &self.after
        {
            id.fetch_add(1, Ordering::SeqCst);
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("不可退回摘要审批")
    }
    fn permits_review(&self, r: Right) -> bool {
        self.deny != Some(r)
    }
    async fn review(&mut self, p: Review<'_>) -> Option<Answer> {
        self.delivered.push(p.entry.clone());
        if let Some(old) = self.stale.take() {
            return Some(old);
        }
        if self.refuse {
            return Some(p.refuse());
        }
        let Some(d) = p.details() else {
            return Some(p.open());
        };
        assert_eq!(d.tool, "archive");
        assert_eq!(d.impact.action, "归档");
        assert_eq!(d.impact.parameters, "保留原件，按原文追加批注");
        assert_eq!(d.impact.permissions, "读取当前条目，写入本地归档箱");
        assert_eq!(d.impact.consequences, "增加一份副本，不外发");
        self.bodies
            .push((d.impact.target.clone(), d.arguments.clone()));
        self.stale = Some(p.details()?.approve());
        self.before_reply().await;
        match self.fault {
            Fault::Detach => None,
            Fault::OpenTwice => Some(p.open()),
            _ => Some(d.approve()),
        }
    }
}

impl Host {
    async fn before_reply(&mut self) {
        if let Some(flag) = &self.change {
            flag.store(true, Ordering::SeqCst)
        }
        if self.revoke {
            self.deny = Some(Right::Read)
        }
        if self.expire {
            tokio::time::sleep(Duration::from_secs(2)).await
        }
        if let Some(c) = &self.cancel {
            c.cancel()
        }
    }
}

async fn run(
    p: &mut Archive,
    h: &mut Host,
    note: &str,
    ttl: u64,
) -> (Result<String, Failure>, Vec<Action>) {
    let (dir, mut session, c) = prepare(p, note).unwrap();
    let cancel = h.cancel.clone().unwrap_or_default();
    let mut run = Run {
        session: &mut session,
        product: p,
        ui: h,
        approval_timeout: Duration::from_secs(ttl),
    };
    let reply = run.handle(&c, &cancel).await.map(|out| {
        assert_eq!(out.failed, out.content != "已记录");
        out.content
    });
    assert_eq!(run.handle(&c, &cancel).await.unwrap_err(), Failure::Policy);
    let binding = session.binding().clone();
    drop(session);
    let s = Session::open(dir.path(), binding).unwrap();
    let actions = s
        .since(0)
        .unwrap()
        .iter()
        .map(|e| e.action.clone())
        .collect::<Vec<_>>();
    drop(s);
    dir.close().unwrap();
    (reply, actions)
}

fn stopped(pair: (Result<String, Failure>, Vec<Action>), p: &Archive, reason: Failure) {
    let (reply, actions) = pair;
    assert_eq!(reply, Err(reason));
    assert!(p.saved.is_empty());
    assert!(
        !actions
            .iter()
            .any(|a| matches!(a, Action::Decide { .. } | Action::Result { .. }))
    );
}

fn wall() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[tokio::test]
async fn exact_long_body_and_one_result() {
    let mut p = Archive::new("收件箱/42");
    let mut h = Host::default();
    let text = format!("{}独有末尾", "多行\n".repeat(24_000));
    let before = wall();
    let (reply, a) = run(&mut p, &mut h, &text, 180).await;
    assert_eq!(reply.unwrap(), "已记录");
    assert_eq!(h.delivered.len(), 2);
    assert_eq!(h.delivered[0], h.delivered[1]);
    let Action::Propose {
        expires,
        summary,
        call,
        version,
    } = &h.delivered[0].action
    else {
        panic!()
    };
    assert_eq!(summary, "归档当前条目");
    assert!((before + 180..=wall() + 181).contains(expires));
    assert_eq!(
        h.bodies,
        [("收件箱/42".into(), serde_json::json!({"note":text}))]
    );
    assert_eq!(p.saved.len(), 1);
    assert_eq!(p.saved[0].0, h.bodies[0].0);
    assert_eq!(p.saved[0].1.arguments, h.bodies[0].1);
    assert!(matches!(&a[3],Action::Decide{proposal:3,approve:true,version:v,..} if v==version));
    assert!(
        matches!(&a[4],Action::Result{failed:false,content,call:k} if k==call && content=="已记录")
    );
    assert_eq!(
        a.iter()
            .filter(|a| matches!(a, Action::Result { .. }))
            .count(),
        1
    );
    let log = serde_json::to_string(&a).unwrap();
    for private in [
        "独有末尾",
        "收件箱/42",
        "增加一份副本",
        "按原文追加批注",
        "写入本地归档箱",
    ] {
        assert!(!log.contains(private))
    }
}

#[tokio::test]
async fn refuse_without_read_then_apply_again() {
    let mut p = Archive::new("甲");
    let mut h = Host {
        refuse: true,
        deny: Some(Right::Read),
        ..Host::default()
    };
    let (reply, a) = run(&mut p, &mut h, "一", 15).await;
    assert_eq!(reply.unwrap(), "用户拒绝了本次操作");
    assert!(matches!(
        &a[3],
        Action::Decide {
            proposal: 3,
            approve: false,
            ..
        }
    ));
    assert!(!a.iter().any(|a| matches!(a, Action::Result { .. })));
    assert!(h.bodies.is_empty() && p.saved.is_empty());
    assert_eq!(
        run(&mut p, &mut Host::default(), "二", 15).await.0.unwrap(),
        "已记录"
    );
    assert_eq!(p.saved.len(), 1);
}

#[tokio::test]
async fn denied_at_each_boundary() {
    for (deny, revoke, full) in [
        (Some(Right::Preview), false, 0),
        (Some(Right::Read), false, 0),
        (Some(Right::Refuse), false, 0),
        (Some(Right::Approve), false, 1),
        (None, true, 1),
    ] {
        let mut h = Host {
            deny,
            refuse: deny == Some(Right::Refuse),
            revoke,
            ..Host::default()
        };
        let mut p = Archive::new("甲");
        stopped(run(&mut p, &mut h, "私有", 15).await, &p, Failure::Policy);
        assert_eq!(h.bodies.len(), full);
        assert_eq!(
            h.delivered.len(),
            if deny == Some(Right::Preview) {
                0
            } else {
                1 + full
            }
        );
    }
}

#[tokio::test]
async fn another_receipt_cannot_answer_even_with_identical_fields() {
    for (target, note) in [("甲", "一"), ("乙", "二")] {
        let mut h = Host::default();
        assert!(
            run(&mut Archive::new("甲"), &mut h, "一", 15)
                .await
                .0
                .is_ok()
        );
        let mut p = Archive::new(target);
        stopped(run(&mut p, &mut h, note, 15).await, &p, Failure::Policy);
        assert_eq!(h.bodies.len(), 1);
    }
}

#[tokio::test]
async fn same_version_changed_target_and_incomplete_plan() {
    let mut p = Archive::new("甲");
    let mut h = Host {
        change: Some(p.alter.clone()),
        ..Host::default()
    };
    stopped(run(&mut p, &mut h, "一", 15).await, &p, Failure::Policy);
    assert_eq!(h.bodies[0].0, "甲");
    for target in [" ".to_owned(), "x".repeat(256 * 1024 + 1)] {
        let mut p = Archive::new(&target);
        let mut h = Host::default();
        stopped(run(&mut p, &mut h, "一", 15).await, &p, Failure::Policy);
        assert!(h.delivered.is_empty())
    }
}

#[tokio::test]
async fn expired_or_cancelled_during_read() {
    for expire in [true, false] {
        let mut h = Host {
            expire,
            cancel: (!expire).then(|| Arc::new(Cancellation::new())),
            ..Host::default()
        };
        let mut p = Archive::new("甲");
        stopped(
            run(&mut p, &mut h, "一", 1).await,
            &p,
            if expire {
                Failure::Policy
            } else {
                Failure::Cancelled
            },
        );
        assert_eq!(h.bodies.len(), 1);
    }
}

#[tokio::test]
async fn lost_controller_disconnect_and_repeated_open() {
    for fault in [Fault::Replace, Fault::Detach, Fault::OpenTwice] {
        let mut p = Archive::new("甲");
        let mut h = Host {
            fault,
            ..Host::default()
        };
        stopped(run(&mut p, &mut h, "一", 15).await, &p, Failure::Policy);
        assert_eq!(
            h.bodies.len(),
            usize::from(!matches!(fault, Fault::Replace))
        );
    }
}

#[tokio::test]
async fn legacy_yes_cannot_approve_detailed_request() {
    let mut p = Archive::new("甲");
    let (dir, mut session, c) = prepare(&p, "一").unwrap();
    let result = tool_consumer::handle(&mut session, &mut p, &c, true, &Cancellation::new()).await;
    assert_eq!(result.unwrap_err(), Failure::Policy);
    assert!(p.saved.is_empty());
    assert!(
        !session
            .since(0)
            .unwrap()
            .iter()
            .any(|e| matches!(e.action, Action::Decide { .. }))
    );
    drop(session);
    dir.close().unwrap();
}

#[tokio::test]
async fn decision_survives_execution_precondition_change() {
    let mut p = Archive::new("甲");
    let mut h = Host {
        after: Some(p.generation.clone()),
        ..Host::default()
    };
    let (reply, a) = run(&mut p, &mut h, "一", 15).await;
    assert_eq!(reply.unwrap(), "未执行");
    assert!(matches!(&a[3], Action::Decide { approve: true, .. }));
    assert!(matches!(&a[4],Action::Result{failed:true,content,..} if content=="未执行"));
    assert!(p.saved.is_empty());
}

impl Control for Host {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        b.session == "demo"
            && b.product == "archive"
            && b.workspace == "private"
            && matches!(
                a,
                Access::Read
                    | Access::Run { recorded: false }
                    | Access::Bind(..)
                    | Access::Publish(_)
            )
    }
}

#[tokio::test]
async fn managed_delegate_and_actual_model_response() {
    let model = Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    for refuse in [true, false] {
        let mut h = Host {
            refuse,
            ..Host::default()
        };
        let mut p = Archive::new("甲");
        let (dir, s) = support::session(&model.id().to_string()).unwrap();
        let b = s.binding().clone();
        let (mut m, mut recovery) =
            Managed::bind(s, &mut p, &mut h, model.clone(), &["archive"]).unwrap();
        let v = m.status().unwrap().selection;
        let selected = m
            .publish(
                &v,
                &[Registration {
                    name: "archive".into(),
                    source: "local".into(),
                    allowed: true,
                }],
            )
            .unwrap();
        let before = wall();
        let result = m
            .start(&selected, "ask", "归档", offline::turn(&model, "one"), None)
            .await
            .unwrap();
        assert!(matches!(result,Start::Finished(report) if report.exit==Exit::Complete));
        drop(m);
        assert!(recovery.take().unwrap().is_none());
        assert_eq!(p.saved.len(), usize::from(!refuse));
        assert_eq!(h.bodies.len(), usize::from(!refuse));
        assert!(
            matches!(h.delivered[0].action,Action::Propose{expires,..} if (before+15..=wall()+16).contains(&expires))
        );
        let s = Session::open(dir.path(), b).unwrap();
        let text = if refuse {
            "已收到拒绝"
        } else {
            "已收到成功"
        };
        assert!(
            s.since(0)
                .unwrap()
                .iter()
                .any(|e| matches!(&e.action,Action::Assistant{text:msg,..} if msg==text))
        );
        drop(s);
        dir.close().unwrap();
    }
}

#[tokio::test]
async fn product_denial_never_becomes_an_approval() {
    let mut p = Archive::new("甲");
    let mut h = Host::default();
    let (reply, a) = run(&mut p, &mut h, "禁止归档", 15).await;
    assert_eq!(reply.unwrap(), "产品拒绝");
    assert!(h.delivered.is_empty() && p.saved.is_empty());
    assert!(matches!(a[2], Action::Observe { failed: true, .. }));
}
