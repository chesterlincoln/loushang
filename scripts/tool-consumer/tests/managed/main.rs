mod model;
#[path = "../../offline.rs"]
mod offline;
mod policy;
mod recovery;
use loushang::{
    agent::{Exit, Failure, Report},
    ai::{CallError, Cancellation, Catalog, Model, Prepared, Recorder, Tool, ToolCall},
    harness::{
        Action, Binding, Disposition, Entry, Error as Storage, ExecutionRecovery, Session, State,
        governance::{Interaction, Outcome, Product, Recording, Request, Sampling, Start},
        managed::{Access, Control, Error, Managed},
        tools::{Change::*, Error as Choice, Registration, View},
    },
};
use offline::turn;
use std::{
    collections::VecDeque,
    fs::Permissions,
    os::unix::fs::PermissionsExt,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tempfile::TempDir;
use tool_consumer::Inbox;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    Publish,
    Read,
}

#[derive(Default)]
struct Host {
    checks: Arc<Mutex<VecDeque<(Check, bool)>>>,
    full: bool,
    allow: bool,
    cancel: Option<Cancellation>,
    revoke_after: Option<&'static str>,
    revoked: bool,
    disconnected: Arc<AtomicBool>,
    asked: usize,
    replace: Arc<AtomicBool>,
}

impl Host {
    fn next_check(&self, action: &Access<'_>) -> bool {
        let Some((expected, grant)) = self.checks.lock().unwrap().pop_front() else {
            return true;
        };
        let actual = match action {
            Access::Read => Check::Read,
            Access::Publish(_) => Check::Publish,
            _ => panic!("发布期间出现额外鉴权"),
        };
        assert_eq!(actual, expected);
        grant
    }
}

impl Control for Host {
    fn permits(&self, b: &Binding, action: Access<'_>) -> bool {
        if b.product != "inbox" || self.revoked || !self.next_check(&action) {
            return false;
        }
        match action {
            Access::Edit(Only(_) | ResetAll) => self.full,
            Access::Publish(rows) => rows
                .iter()
                .all(|r| r.source == "local" || r.source == "other"),
            _ => true,
        }
    }
}

#[async_trait::async_trait]
impl Interaction for Host {
    fn verify(&self) -> Result<(), Failure> {
        if self.disconnected.load(Ordering::SeqCst) {
            return Err(Failure::Policy);
        }
        Ok(())
    }
    fn committed(&mut self, e: &Entry) {
        if matches!(e.action, Action::Decide { approve: true, .. }) {
            self.replace.store(true, Ordering::SeqCst)
        }
        self.revoked |= matches!(
            (self.revoke_after, &e.action),
            (Some("decision"), Action::Decide { approve: true, .. })
                | (Some("result"), Action::Result { .. })
        );
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        self.asked += 1;
        if let Some(c) = &self.cancel {
            c.cancel()
        }
        Some(self.allow)
    }
}

fn home() -> TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn model() -> Model {
    Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone()
}
fn open(root: &TempDir, m: &Model) -> Session {
    Session::open(
        root.path(),
        Binding {
            session: "same".into(),
            product: "inbox".into(),
            workspace: "private".into(),
            model: m.id().to_string(),
        },
    )
    .unwrap()
}
fn bind<'a>(
    root: &TempDir,
    m: &Model,
    product: &'a mut dyn Product,
    host: &'a mut Host,
) -> (Managed<'a>, ExecutionRecovery) {
    Managed::bind(open(root, m), product, host, m.clone(), &["archive"]).unwrap()
}

fn assert_complete(result: Result<Start, Error>, tools: u16) {
    let Start::Finished(report) = result.unwrap() else {
        panic!("任务意外重放")
    };
    assert_eq!(
        report,
        Report {
            turns: 1 + tools,
            tools,
            exit: Exit::Complete
        }
    );
}

fn row(allowed: bool) -> Registration {
    Registration {
        name: "archive".into(),
        source: "local".into(),
        allowed,
    }
}
fn publish(managed: &mut Managed<'_>) -> View {
    let status = managed.status().unwrap();
    assert!(!status.published);
    let initial = status.selection;
    assert!(initial.active().is_empty());
    managed.publish(&initial, &[row(true)]).unwrap()
}

#[derive(Default)]
struct Audit(Vec<(u16, String)>);
struct Attempt;
#[async_trait::async_trait]
impl Recorder for Attempt {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        assert_eq!(request.attempt, 1);
        Ok(())
    }
}
impl Recording for Audit {
    fn bind(&mut self, s: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        assert_eq!(s.binding.product, "inbox");
        assert_eq!(s.model, &model());
        self.0.push((s.round, s.product_revision.into()));
        Ok(Arc::new(Attempt))
    }
}

#[tokio::test]
async fn refusal_and_success_reach_the_model_and_survive_reopen() {
    for allow in [false, true] {
        let root = home();
        let m = model();
        let mut inbox = Inbox::new("archive");
        let mut ui = Host {
            allow,
            full: true,
            ..Host::default()
        };
        let (mut session, mut recovery) = bind(&root, &m, &mut inbox, &mut ui);
        let original = publish(&mut session);
        let off = session.edit(&original, Only(&[])).unwrap();
        let empty = session
            .start(&off, "empty", "仅查看", turn(&m, "none"), None)
            .await;
        assert_complete(empty, 0);
        let back = session.edit(&off, ResetAll).unwrap();
        let mut audit = Audit::default();
        let done = session
            .start(&back, "new", "归档", turn(&m, "one"), Some(&mut audit))
            .await;
        assert_complete(done, 1);
        assert_eq!(audit.0.len(), 2);
        assert_eq!(audit.0[0].0, 1);
        assert_eq!(audit.0[1], (2, audit.0[0].1.clone()));
        assert!(matches!(
            session
                .start(&back, "new", "归档", turn(&m, "one"), Some(&mut audit))
                .await,
            Ok(Start::Replayed(4))
        ));
        assert_eq!(audit.0.len(), 2);
        assert!(matches!(recovery.take(), Err(Storage::Busy)));
        drop(session);
        assert!(recovery.take().unwrap().is_none());
        assert_eq!(ui.asked, 1);
        assert_eq!(inbox.recorded, if allow { vec!["one"] } else { vec![] });
        let writer = open(&root, &m);
        assert_eq!(writer.state(), &State::Idle);
        check_result(writer.since(0).unwrap(), allow);
        drop(writer);
        root.close().unwrap()
    }
}

fn check_result(entries: &[Entry], allow: bool) {
    assert!(
        matches!(&entries[1].action,Action::Assistant{text,calls} if text=="本轮没有工具" && calls.is_empty())
    );
    let log = &entries[3..];
    assert_eq!(log.len(), 6 + usize::from(allow));
    let Action::Assistant { calls, .. } = &log[1].action else {
        panic!()
    };
    assert_eq!(calls.len(), 1);
    let key = &calls[0];
    assert!(
        matches!(&log[2].action,Action::Propose{call,version,..} if call==key&&version=="inbox/1")
    );
    assert!(
        matches!(&log[3].action,Action::Decide{proposal,approve,version,..} if *proposal==log[2].sequence&&*approve==allow&&version=="inbox/1")
    );
    if allow {
        assert_eq!(
            log[4].action,
            Action::Result {
                call: key.clone(),
                content: "已记录".into(),
                failed: false
            }
        );
    } else {
        assert!(
            !entries
                .iter()
                .any(|e| matches!(e.action, Action::Result { .. }))
        );
    }
    assert_eq!(
        log[log.len() - 2].action,
        Action::Assistant {
            text: if allow {
                "已收到成功"
            } else {
                "已收到拒绝"
            }
            .into(),
            calls: vec![]
        }
    );
    assert!(matches!(
        log.last().unwrap().action,
        Action::Finish { success: true, .. }
    ));
}
