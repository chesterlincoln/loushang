//! 真实磁盘写者和受管视图。复用示例的本机适配器发送格式。
#[path = "../../examples/read_lines/local.rs"]
mod local;

use super::{Local, permit};
use loushang::{
    agent::{Exit, Failure},
    ai::{
        Adapter, CallError, CallOptions, Catalog, Model, Output, Request as Sample, Tool, ToolCall,
    },
    harness::{
        Action, Binding, Entry, Session,
        governance::{
            Interaction, Outcome, Product, Request, Start, Turn,
            approval::{Answer, Review, Right},
        },
        managed::{Access, Control, Error as GateError, Managed},
        plugins::Registry,
        tools::{Change, Error as Choice, Registration, View},
        work::Stage,
    },
    hosting::{Cancellation, Grant, WorkspaceRoots, discovery::Query},
    production::coding::{
        project::Profile,
        study::{Scope, Study},
    },
};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

const TOOLS: [&str; 2] = ["read_lines", "read"];
const ALL: [&str; 3] = ["read_lines", "read", "write"];

fn setup(study: &Study<'_>) -> (Model, Binding) {
    let model = Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let binding = Binding {
        product: "coding.study.v1".into(),
        session: "study".into(),
        workspace: study.revision(),
        model: model.id().to_string(),
    };
    (model, binding)
}
fn writer(home: &Local, b: &Binding) -> Session {
    Session::open(home.0.path().join("state"), b.clone()).unwrap()
}
fn row(name: &str) -> Registration {
    Registration {
        name: name.into(),
        source: "coding".into(),
        allowed: true,
    }
}

// 本地读取已成功，在交给治理写入 Observe 之前收回原登记。
struct Revoke<'a> {
    inner: &'a mut dyn Product,
    roots: &'a WorkspaceRoots,
    revoked: Cell<bool>,
}
#[async_trait::async_trait]
impl Product for Revoke<'_> {
    fn revision(&self) -> String {
        self.inner.revision()
    }
    fn instructions(&self) -> String {
        self.inner.instructions()
    }
    fn tools(&self) -> Vec<Tool> {
        self.inner.tools()
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        let observation = self.inner.inspect(c);
        if let Request::Observed(o) = &observation
            && !o.failed
        {
            assert!(o.content.contains("amount(unit)"));
            self.roots.revoke();
            self.revoked.set(true);
        }
        observation
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("unexpected write")
    }
}

#[tokio::test(flavor = "current_thread")]
async fn revoked_observation_is_not_committed_or_sent() {
    let home = Local::new("not selected");
    fs::write(
        home.file("bill.rs"),
        "private\nlet unit = base();\namount(unit)\n",
    )
    .unwrap();
    fs::write(home.file("unit.rs"), "fn base() -> u32 { 0 }\n").unwrap();
    let task = home.task();
    let scope = Scope::open(&task, ".", &["rs"]).unwrap();
    let stop = Cancellation::new();
    let report = scope
        .discovery()
        .inspect(Query::Literal("amount("), &stop)
        .unwrap();
    let full = [Grant {
        path: "unit.rs".into(),
        writable: false,
    }];
    let mut study = scope
        .select(&[permit(&scope, &report.files()[0], 2..=3)], &stop)
        .unwrap()
        .with_files(
            Profile::ReadOnly,
            &full,
            full.to_vec(),
            Registry::new(&[]).unwrap(),
        )
        .unwrap();
    let (model, binding) = setup(&study);
    let mut probe = Revoke {
        inner: &mut study,
        roots: &home.1,
        revoked: Cell::new(false),
    };
    let mut host = local::Host {
        roots: &home.1,
        binding: binding.clone(),
        allow: true,
        answer: String::new(),
    };
    let attempts = Arc::new(AtomicUsize::new(0));
    let turn = turn(&model, &stop, Script::Observe(attempts.clone()));
    let (mut session, mut recovery) = Managed::bind(
        writer(&home, &binding),
        &mut probe,
        &mut host,
        model,
        &TOOLS,
    )
    .unwrap();
    let first = session.status().unwrap().selection;
    let view = session.publish(&first, &TOOLS.map(row)).unwrap();
    let result = session.start(&view, "read", "核对", turn, None).await;
    assert!(matches!(result, Err(GateError::Run(Failure::Policy))));
    assert!(matches!(
        session.status(),
        Err(GateError::Run(Failure::Policy))
    ));
    drop(session);
    assert!(recovery.take().unwrap().is_none());
    assert!(probe.revoked.get());
    assert_eq!(attempts.load(Ordering::Relaxed), 2);
    assert!(host.answer.is_empty());
    let log = writer(&home, &binding);
    let facts = log.since(0).unwrap();
    assert_eq!(
        facts
            .iter()
            .filter(|e| matches!(e.action, Action::Assistant { .. }))
            .count(),
        2
    );
    let observed: Vec<_> = facts
        .iter()
        .filter_map(|e| match &e.action {
            Action::Observe {
                content, failed, ..
            } => Some((content, *failed)),
            _ => None,
        })
        .collect();
    assert!(matches!(observed.as_slice(),[(s,true)] if s.contains("path")&&!s.contains("amount")));
}

struct Reviewer<'a> {
    binding: &'a Binding,
    roots: &'a WorkspaceRoots,
    reduced: &'a AtomicBool,
    accept: bool,
}
impl Control for Reviewer<'_> {
    fn permits(&self, b: &Binding, access: Access<'_>) -> bool {
        if b != self.binding {
            return false;
        }
        match access {
            Access::Bind(_, names) => names == ALL,
            Access::Read | Access::Run { recorded: false } | Access::Edit(_) => true,
            Access::Publish(rows) => {
                rows.iter().map(|r| r.name.as_str()).eq(ALL)
                    && rows.iter().all(|r| {
                        r.source == "coding"
                            && r.allowed
                                == (!self.reduced.load(Ordering::Relaxed) || r.name == "read")
                    })
            }
            _ => false,
        }
    }
}
#[async_trait::async_trait]
impl Interaction for Reviewer<'_> {
    fn verify(&self) -> Result<(), Failure> {
        self.roots.verify().map_err(|_| Failure::Policy)
    }
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("legacy approval")
    }
    fn permits_review(&self, _: Right) -> bool {
        true
    }
    async fn review(&mut self, r: Review<'_>) -> Option<Answer> {
        let Some(details) = r.details() else {
            return Some(r.open());
        };
        assert_eq!(details.tool, "write");
        assert_eq!(details.arguments, &replacement());
        let impact = details.impact;
        assert_eq!(impact.target, "other.rs");
        assert!(impact.parameters.contains("-before") && impact.parameters.contains("+after"));
        assert!(!impact.permissions.contains("a.rs"));
        Some(if self.accept {
            details.approve()
        } else {
            r.refuse()
        })
    }
}

fn replacement() -> Value {
    json!({"path":"other.rs","text":"after\n"})
}
enum Script {
    Observe(Arc<AtomicUsize>),
    Write(bool),
    Reduced,
}

#[async_trait::async_trait]
impl Adapter for Script {
    fn prepare(&self, r: Sample<'_>) -> Result<Value, CallError> {
        use loushang::ai::Message;
        let tools: Vec<_> = r.context.tools.iter().map(|t| t.name.as_str()).collect();
        let messages = r.context.messages.as_slice();
        match self {
            Self::Observe(count) => {
                count.fetch_add(1, Ordering::Relaxed);
                local::ModelStub.prepare(r)
            }
            Self::Reduced => {
                assert_eq!(tools, ["read"]);
                assert!(matches!(messages, [Message::User(_)]));
                Ok(json!("已收窄"))
            }
            Self::Write(approve) => {
                assert_eq!(tools, ALL);
                match messages.last() {
                    Some(Message::User(_)) => Ok(json!(["edit", "write", replacement()])),
                    Some(Message::Tool {
                        id,
                        failed,
                        content,
                    }) if id == "edit" => {
                        assert_ne!(failed, approve);
                        if *approve {
                            let data: Value = serde_json::from_str(content).unwrap();
                            assert_eq!(data["method"], "files.v1");
                            assert_eq!(data["event"], "Written");
                        } else {
                            assert!(content.contains("拒绝"))
                        }
                        Ok(json!("完成"))
                    }
                    _ => Err(CallError::Protocol),
                }
            }
        }
    }
    async fn send(&self, p: &Value, out: &Output) -> Result<(), CallError> {
        local::ModelStub.send(p, out).await
    }
}
fn turn(model: &Model, stop: &Cancellation, script: Script) -> Turn {
    let mut t = Turn::new(model.clone());
    t.options = CallOptions::with_adapter(script);
    t.options.cancellation = stop.clone();
    t
}

async fn narrow(session: &mut Managed<'_>, previous: &View, model: &Model, stop: &Cancellation) {
    let mut rows = ALL.map(row);
    rows[0].allowed = false;
    rows[2].allowed = false;
    let restricted = session.publish(previous, &rows).unwrap();
    assert_eq!(restricted.active(), ["read"]);
    let stale = session
        .start(
            previous,
            "old",
            "旧权限",
            turn(model, stop, Script::Write(true)),
            None,
        )
        .await;
    assert!(matches!(stale, Err(GateError::Choice(Choice::Stale))));
    let current = session.edit(&restricted, Change::ResetAll).unwrap();
    assert_eq!(current.active(), ["read"]);
    let result = session
        .start(
            &current,
            "less",
            "继续",
            turn(model, stop, Script::Reduced),
            None,
        )
        .await
        .unwrap();
    assert!(
        matches!(result,Start::Finished(report) if report.exit==Exit::Complete&&report.tools==0)
    );
}

fn confirm(home: &Local, binding: &Binding, study: &Study<'_>, approve: bool) {
    let log = writer(home, binding);
    let entries = log.since(0).unwrap();
    assert!(
        entries
            .iter()
            .any(|e| matches!(e.action,Action::Decide{approve:a,..} if a==approve))
    );
    let work = study.work(&log);
    assert_eq!(work.method, "files.v1");
    assert_eq!(work.check, None);
    assert_eq!(work.baseline, None);
    assert_eq!(work.changes.len(), usize::from(approve));
    assert_eq!(
        fs::read_to_string(home.file("other.rs")).unwrap(),
        if approve { "after\n" } else { "before\n" }
    );
    assert_eq!(
        work.stage,
        if approve { Stage::Changed } else { Stage::Open }
    );
    if approve {
        fs::write(home.file("other.rs"), "rival\n").unwrap();
        assert_eq!(study.work(&log).stage, Stage::Stale);
    }
}

#[tokio::test(flavor = "current_thread")]
async fn write_requires_detailed_approval_and_projects_only_real_changes() {
    for approve in [false, true] {
        let home = Local::new("private\nhit\n");
        fs::write(home.file("other.rs"), "before\n").unwrap();
        let task = home.task();
        let scope = Scope::open(&task, ".", &["rs"]).unwrap();
        let stop = Cancellation::new();
        let report = scope
            .discovery()
            .inspect(Query::Literal("hit"), &stop)
            .unwrap();
        let full = [Grant {
            path: "other.rs".into(),
            writable: true,
        }];
        let mut study = scope
            .select(&[permit(&scope, &report.files()[0], 2..=2)], &stop)
            .unwrap()
            .with_files(
                Profile::Development,
                &full,
                full.to_vec(),
                Registry::new(&[]).unwrap(),
            )
            .unwrap();
        let (model, binding) = setup(&study);
        let reduced = AtomicBool::new(false);
        let mut host = Reviewer {
            binding: &binding,
            roots: &home.1,
            reduced: &reduced,
            accept: approve,
        };
        let (mut session, mut recovery) = Managed::bind(
            writer(&home, &binding),
            &mut study,
            &mut host,
            model.clone(),
            &ALL,
        )
        .unwrap();
        let first = session.status().unwrap().selection;
        let view = session.publish(&first, &ALL.map(row)).unwrap();
        let result = session
            .start(
                &view,
                "edit",
                "更新",
                turn(&model, &stop, Script::Write(approve)),
                None,
            )
            .await
            .unwrap();
        assert!(
            matches!(result,Start::Finished(report) if report.exit==Exit::Complete&&report.tools==1)
        );
        if !approve {
            reduced.store(true, Ordering::Relaxed);
            narrow(&mut session, &view, &model, &stop).await;
        }
        drop(session);
        assert!(recovery.take().unwrap().is_none());
        confirm(&home, &binding, &study, approve);
    }
}
