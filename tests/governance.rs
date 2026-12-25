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
#[tokio::test]
async fn no_effect_without_stable_fresh_approval() {
    for case in 0..5 {
        let (mut s, mut n, mut ui, c, _dir) = fixture();
        let token = Cancellation::new();
        match case {
            0 => ui.choice = Some(false),
            1 => ui.choice = None,
            2 => ui.change = Some(n.changed.clone()),
            3 => ui.cancel = Some(token.clone()),
            _ => (),
        }
        let mut r = Run {
            session: &mut s,
            product: &mut n,
            ui: &mut ui,
            approval_timeout: Duration::from_secs(if case == 4 { 0 } else { 10 }),
        };
        let out = r.handle(&c, &token).await;
        if case == 0 {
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
        if case == 2 {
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
    assert!(ui.notice.contains("核实"));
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
