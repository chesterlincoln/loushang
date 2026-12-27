use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{Action, Binding, Entry, Session, State, governance::*},
};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
struct Notes {
    changed: Arc<AtomicBool>,
    missing: bool,
    signature: Arc<AtomicBool>,
    generation: Arc<AtomicBool>,
    writes: usize,
    unknown: bool,
    cancel_during: bool,
    fault: Option<std::path::PathBuf>,
}
#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "save".into()
    }
    fn revision(&self) -> String {
        self.generation.load(Ordering::SeqCst).to_string()
    }
    fn tools(&self) -> Vec<Tool> {
        if self.missing {
            return vec![];
        }
        vec![Tool {
            name: "save".into(),
            description: format!("save {}", self.signature.load(Ordering::SeqCst)),
            parameters: serde_json::json!({"type":"object"}),
        }]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Approval {
            summary: "save".into(),
            version: self.changed.load(Ordering::SeqCst).to_string(),
        }
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        token: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.writes += 1;
        if self.cancel_during {
            token.cancel()
        }
        if let Some(path) = &self.fault {
            std::fs::rename(path, path.with_extension("saved")).unwrap();
            std::fs::create_dir(path).unwrap();
        }
        if self.unknown {
            return Err(Failure::Unresolved);
        }
        Ok(Outcome {
            content: "saved".into(),
            failed: false,
        })
    }
}
struct Owner {
    choice: Option<bool>,
    change: Option<Arc<AtomicBool>>,
    cancel: Option<Cancellation>,
    seq: Vec<u64>,
    slow: bool,
    notice: String,
}
#[async_trait::async_trait]
impl Interaction for Owner {
    fn committed(&mut self, e: &Entry) {
        self.seq.push(e.sequence)
    }
    fn text(&mut self, s: &str) {
        self.notice = s.into()
    }
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        assert_eq!(self.seq.last(), Some(&e.sequence));
        if self.slow {
            std::future::pending::<()>().await;
        }
        if let Some(c) = &self.change {
            c.store(true, Ordering::SeqCst)
        }
        if let Some(c) = &self.cancel {
            c.cancel()
        }
        self.choice
    }
}
fn fixture() -> (Session, Notes, Owner, ToolCall, tempfile::TempDir) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut s = Session::open(
        dir.path(),
        Binding {
            session: "notes".into(),
            product: "notes".into(),
            workspace: "library".into(),
            model: "offline".into(),
        },
    )
    .unwrap();
    s.apply(
        "begin",
        Action::Begin {
            prompt: "save".into(),
        },
    )
    .unwrap();
    let n = Notes {
        changed: Arc::default(),
        signature: Arc::default(),
        generation: Arc::default(),
        missing: false,
        writes: 0,
        unknown: false,
        cancel_during: false,
        fault: None,
    };
    let c = ToolCall {
        id: "one".into(),
        name: "save".into(),
        arguments: serde_json::json!({}),
    };
    s.apply(
        "assistant",
        Action::Assistant {
            text: String::new(),
            calls: vec![call_key(&n, &c).unwrap()],
        },
    )
    .unwrap();
    let ui = Owner {
        choice: Some(true),
        change: None,
        cancel: None,
        seq: vec![],
        slow: false,
        notice: String::new(),
    };
    (s, n, ui, c, dir)
}
#[tokio::test]
async fn approval_is_once_and_persisted_before_result() {
    let (mut s, mut n, mut ui, c, _dir) = fixture();
    let mut r = Run {
        session: &mut s,
        product: &mut n,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    };
    assert_eq!(
        r.handle(&c, &Cancellation::new()).await.unwrap().content,
        "saved"
    );
    assert!(r.handle(&c, &Cancellation::new()).await.is_err());
    assert_eq!(n.writes, 1);
    assert_eq!(ui.seq, [3, 4, 5]);
    assert!(matches!(
        s.since(3).unwrap()[0].action,
        Action::Decide { approve: true, .. }
    ));
    assert!(matches!(
        s.since(4).unwrap()[0].action,
        Action::Result { .. }
    ));
}

enum ApprovalFault {
    Refuse,
    Disconnect,
    Changed,
    Cancel,
    BadTimeout,
}

impl ApprovalFault {
    fn arrange(&self, notes: &Notes, ui: &mut Owner, token: &Cancellation) -> Duration {
        match self {
            Self::Refuse => ui.choice = Some(false),
            Self::Disconnect => ui.choice = None,
            Self::Changed => ui.change = Some(notes.changed.clone()),
            Self::Cancel => ui.cancel = Some(token.clone()),
            Self::BadTimeout => return Duration::ZERO,
        }
        Duration::from_secs(10)
    }
}

#[tokio::test]
async fn no_effect_without_stable_fresh_approval() {
    use ApprovalFault::*;
    for case in [Refuse, Disconnect, Changed, Cancel, BadTimeout] {
        let (mut s, mut n, mut ui, c, _dir) = fixture();
        let token = Cancellation::new();
        let approval_timeout = case.arrange(&n, &mut ui, &token);
        let mut r = Run {
            session: &mut s,
            product: &mut n,
            ui: &mut ui,
            approval_timeout,
        };
        let out = r.handle(&c, &token).await;
        if matches!(case, Refuse) {
            assert!(out.unwrap().failed);
            assert_eq!(s.state(), &State::Running)
        } else {
            assert!(out.is_err());
            assert_eq!(s.state(), &State::Idle);
            assert!(matches!(
                s.since(0).unwrap().last().unwrap().action,
                Action::Finish { success: false, .. }
            ));
        }
        if matches!(case, Changed) {
            assert!(ui.notice.contains("重新申请"))
        }
        assert_eq!(n.writes, 0);
    }
}
#[tokio::test]
async fn uncertain_effect_cannot_continue() {
    let (mut s, mut n, mut ui, c, _dir) = fixture();
    n.unknown = true;
    let mut r = Run {
        session: &mut s,
        product: &mut n,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(10),
    };
    assert_eq!(
        r.handle(&c, &Cancellation::new()).await.unwrap_err(),
        Failure::Unresolved
    );
    assert_eq!(s.state(), &State::Unresolved(call_key(&n, &c).unwrap()));
    assert_eq!(ui.seq, [3, 4, 5]);
    assert!(ui.notice.contains("核实"));
}

#[tokio::test]
async fn expiry_and_cancellation_during_execution_are_distinct() {
    for slow in [false, true] {
        let (mut s, mut n, mut ui, c, _dir) = fixture();
        n.cancel_during = true;
        ui.slow = slow;
        let token = Cancellation::new();
        let mut run = Run {
            session: &mut s,
            product: &mut n,
            ui: &mut ui,
            approval_timeout: Duration::from_secs(if slow { 1 } else { 10 }),
        };
        let result = run.handle(&c, &token).await;
        if slow {
            assert_eq!(result.unwrap_err(), Failure::Policy);
            assert_eq!(n.writes, 0);
            assert!(ui.notice.contains("重新申请"))
        } else {
            assert_eq!(result.unwrap().content, "saved");
            assert!(token.is_cancelled());
            assert_eq!(n.writes, 1);
            assert!(matches!(
                s.since(4).unwrap()[0].action,
                Action::Result { .. }
            ));
        }
    }
}
#[tokio::test]
async fn failed_result_requires_reopen_and_never_reexecutes() {
    failed_record(false).await;
}

#[tokio::test]
async fn failed_interrupt_does_not_publish_a_diagnostic() {
    failed_record(true).await;
}

async fn failed_record(unknown: bool) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let (source, mut n, mut ui, c, _dir) = fixture();
    let reenter = || Session::open(dir.path(), source.binding().clone()).unwrap();
    let mut s = reenter();
    for e in source.since(0).unwrap() {
        s.apply(&e.op, e.action.clone()).unwrap();
    }
    let path = dir.path().join("notes.json");
    n.unknown = unknown;
    n.fault = Some(path.clone());
    let mut r = Run {
        session: &mut s,
        product: &mut n,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    };
    assert_eq!(
        r.handle(&c, &Cancellation::new()).await.unwrap_err(),
        Failure::Unresolved
    );
    assert!(r.handle(&c, &Cancellation::new()).await.is_err());
    assert!(ui.notice.is_empty(), "uncertain receipt: {}", ui.notice);
    assert_eq!(ui.seq, [3, 4]);
    assert_eq!(n.writes, 1);
    drop(s);
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(path.with_extension("saved"), &path).unwrap();
    assert_eq!(
        reenter().state(),
        &State::Unresolved(call_key(&n, &c).unwrap())
    );
}
#[tokio::test]
async fn substituted_calls_cannot_start_and_disconnect_closes_the_batch() {
    let (mut s, mut n, mut ui, c, dir) = fixture();
    ui.choice = None;
    let mut r = Run {
        session: &mut s,
        product: &mut n,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    };
    let bad = ToolCall {
        id: "two".into(),
        ..c.clone()
    };
    assert_eq!(
        r.handle(&bad, &Cancellation::new()).await.unwrap_err(),
        Failure::Policy
    );
    assert_eq!(
        r.handle(&c, &Cancellation::new()).await.unwrap_err(),
        Failure::Policy
    );
    assert_eq!(ui.seq, [3, 4]);
    assert_eq!(n.writes, 0);
    let binding = s.binding().clone();
    drop(s);
    let mut s = Session::open(dir.path(), binding).unwrap();
    assert_eq!(s.state(), &State::Idle);
    s.apply(
        "new",
        Action::Begin {
            prompt: "second".into(),
        },
    )
    .unwrap();
    assert!(
        s.apply(
            "again",
            Action::Assistant {
                text: String::new(),
                calls: vec![call_key(&n, &c).unwrap()]
            }
        )
        .is_err()
    );
}
#[tokio::test]
async fn drift_or_invalid_ttl_closes_current_turn() {
    for case in 0..7 {
        let (mut s, mut n, mut ui, mut c, _dir) = fixture();
        let mut ttl = Duration::from_secs(10);
        match case {
            0 => n.missing = true,
            1 => ui.change = Some(n.signature.clone()),
            2 => ui.change = Some(n.generation.clone()),
            3 => ttl = Duration::from_millis(3600001),
            4 => ttl = Duration::from_millis(999),
            5 => c.name = "delete".into(),
            _ => c.arguments = serde_json::json!({"extra":true}),
        }
        let mut r = Run {
            session: &mut s,
            product: &mut n,
            ui: &mut ui,
            approval_timeout: ttl,
        };
        assert_eq!(
            r.handle(&c, &Cancellation::new()).await.unwrap_err(),
            Failure::Policy
        );
        assert_eq!(n.writes, 0);
        assert_eq!(s.state(), &State::Idle);
    }
}

use loushang::{
    agent::Exit,
    ai::{Adapter, CallError, CallOptions, Catalog, Message, Output, Part, Request as Input, Stop},
};
use serde_json::{Value, json};

struct Author;
#[async_trait::async_trait]
impl Adapter for Author {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, input: Input<'_>) -> Result<Value, CallError> {
        if let Some(Message::Tool { id, .. }) = input.context.messages.last() {
            assert_eq!(id, "call_11");
            assert!(
                matches!(&input.context.messages[input.context.messages.len()-2],Message::Assistant(reply) if reply.calls.len()==1&&reply.calls[0].id==*id&&reply.calls[0].name=="save")
            );
        }
        if matches!(input.context.messages.last(),Some(Message::User(t)) if t=="history") {
            assert!(input.context.messages.iter().all(|m| match m {
                Message::User(_) | Message::AssistantText(_) => true,
                Message::Assistant(r) => r.calls.is_empty() && r.reasoning.is_empty(),
                _ => false,
            }));
            if input.context.messages.len() != 1 {
                assert_eq!(
                    input.context.messages,
                    [
                        Message::User("save".into()),
                        Message::AssistantText("saved".into()),
                        Message::User("history".into()),
                    ]
                );
            }
        }
        Ok(match input.context.messages.last() {
            Some(Message::Tool { failed, .. }) => json!(if *failed { "declined" } else { "saved" }),
            Some(Message::User(text)) if text == "history" => {
                json!(format!("{} messages", input.context.messages.len()))
            }
            _ => Value::Null,
        })
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(text) = v.as_str() {
            out.emit(Part::Text(text.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: "call_11".into(),
            name: "save".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: "{}".into(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
fn turn() -> Turn {
    let mut t = Turn::new(
        Catalog::builtin()
            .unwrap()
            .resolve("deepseek:deepseek-v4-pro")
            .unwrap()
            .clone(),
    );
    t.options = CallOptions::with_adapter(Author);
    t
}
#[tokio::test]
async fn real_driver_reopens_without_replay_and_only_resends_authorized_pairs() {
    let (other, mut notes, mut ui, _, dir) = fixture();
    let mut b = other.binding().clone();
    b.model = turn().model.id().to_string();
    b.session = "actual".into();
    let mut log = Session::open(dir.path(), b.clone()).unwrap();
    let mut r = Run {
        session: &mut log,
        product: &mut notes,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    };
    assert!(
        matches!(r.start("a","save",turn()).await,Ok(Start::Finished(report)) if report.exit==Exit::Complete&&report.tools==1)
    );
    assert_eq!(notes.writes, 1);
    drop(log);
    let mut log = Session::open(dir.path(), b).unwrap();
    let mut r = Run {
        session: &mut log,
        product: &mut notes,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    };
    assert!(matches!(
        r.start("a", "save", turn()).await,
        Ok(Start::Replayed(1))
    ));
    assert!(matches!(
        r.start("a", "change", turn()).await,
        Err(Failure::Duplicate)
    ));
    assert!(
        matches!(r.start("b","save",turn()).await,Ok(Start::Finished(report)) if report.exit==Exit::Failed(Failure::Duplicate))
    );
    let mut authorized = turn();
    authorized.include_history = true;
    r.start("c", "history", authorized).await.unwrap();
    r.start("d", "history", turn()).await.unwrap();
    let texts: Vec<_> = log
        .since(0)
        .unwrap()
        .iter()
        .filter_map(|e| match &e.action {
            Action::Assistant { text, calls } if calls.is_empty() => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["saved", "3 messages", "1 messages"]);
    assert_eq!(notes.writes, 1);
}
#[tokio::test]
async fn model_binding_failure_precedes_begin_and_denial_reaches_next_sampling() {
    let (other, mut notes, mut ui, _, dir) = fixture();
    ui.choice = Some(false);
    let mut b = other.binding().clone();
    b.model = turn().model.id().to_string();
    b.session = "deny".into();
    let mut log = Session::open(dir.path(), b).unwrap();
    let mut r = Run {
        session: &mut log,
        product: &mut notes,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    };
    let mut wrong = turn();
    wrong.model = Catalog::builtin()
        .unwrap()
        .resolve("moonshot:kimi-k3.1-pro")
        .unwrap()
        .clone();
    assert!(matches!(
        r.start("a", "save", wrong).await,
        Err(Failure::Policy)
    ));
    assert!(r.session.since(0).unwrap().is_empty());
    assert!(
        matches!(r.start("a","save",turn()).await,Ok(Start::Finished(report)) if report.exit==Exit::Complete)
    );
    assert!(
        log.since(0)
            .unwrap()
            .iter()
            .any(|e| matches!(&e.action,Action::Assistant{text,..} if text=="declined"))
    );
    assert_eq!(notes.writes, 0);
}
