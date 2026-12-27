//! Exercise the public governance port against a real session and local adapter.
use loushang::{
    agent::{Exit, Failure},
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{Action, Binding, Entry, Session, State, governance::*},
};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Loss {
    BeforeDelivery(u64),
    InDelivery(u64),
    AfterDecision,
    AtAnswer(bool),
    DuringExecution(bool),
    CancelAtDecision,
    InText,
    BeforeText,
    InBind,
    BeforeSdk { recorded: bool },
    Replay,
    DuringObservation,
    Never,
}

#[derive(Default)]
struct Activity {
    revoked: AtomicBool,
    sends: AtomicUsize,
    effects: AtomicUsize,
    tools_reads: AtomicUsize,
    binds: AtomicUsize,
    admission_checks: AtomicUsize,
    preparations: AtomicUsize,
    notifications: AtomicUsize,
}
struct Notes(Loss, Arc<Activity>);
#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        format!("save with version {}", self.revision())
    }
    fn tools(&self) -> Vec<Tool> {
        self.1.tools_reads.fetch_add(1, SeqCst);
        vec![Tool {
            name: "save".into(),
            description: "save".into(),
            parameters: json!({"type":"object"}),
        }]
    }
    fn revision(&self) -> String {
        "1".into()
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        assert!(!self.1.revoked.load(SeqCst));
        if self.0 == Loss::DuringObservation {
            self.1.revoked.store(true, SeqCst);
            return Request::Observed(Outcome {
                content: "read".into(),
                failed: false,
            });
        }
        Request::Approval {
            summary: "save".into(),
            version: "1".into(),
        }
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        assert!(!cancel.is_cancelled() && !self.1.revoked.load(SeqCst));
        self.1.effects.fetch_add(1, SeqCst);
        if let Loss::DuringExecution(unknown) = self.0 {
            self.1.revoked.store(true, SeqCst);
            if unknown {
                return Err(Failure::Unresolved);
            }
        }
        Ok(Outcome {
            content: "saved".into(),
            failed: false,
        })
    }
}

struct Bridge {
    dir: tempfile::TempDir,
    binding: Binding,
    loss: Loss,
    activity: Arc<Activity>,
    cancel: Cancellation,
    replay_seen: Cell<bool>,
    attempted: u64,
    visible: u64,
}

impl Bridge {
    fn revoke_before_sdk(&self) {
        // Simulate loss between the last successful preparation check
        // and entry into the SDK. Neither cancellation token was signalled.
        if let Loss::BeforeSdk { recorded } = self.loss {
            let armed = if recorded {
                self.activity.binds.load(SeqCst) == 1
            } else {
                self.activity.tools_reads.load(SeqCst) >= 2
            };
            if armed && self.activity.admission_checks.fetch_add(1, SeqCst) > 0 {
                self.revoke();
            }
        }
    }

    fn new(loss: Loss) -> Self {
        Self {
            dir: tempfile::Builder::new()
                .permissions(std::fs::Permissions::from_mode(0o700))
                .tempdir()
                .unwrap(),
            binding: Binding {
                session: "book".into(),
                product: "library".into(),
                workspace: "here".into(),
                model: model().id().to_string(),
            },
            loss,
            activity: Arc::default(),
            cancel: Cancellation::new(),
            replay_seen: Cell::new(false),
            attempted: 0,
            visible: 0,
        }
    }
    fn reopen(&self) -> Session {
        Session::open(self.dir.path(), self.binding.clone()).unwrap()
    }
    fn revoke(&self) {
        self.activity.revoked.store(true, SeqCst);
    }
    fn counts(&self) -> (usize, usize) {
        (
            self.activity.sends.load(SeqCst),
            self.activity.effects.load(SeqCst),
        )
    }
    async fn drive(&mut self, session: &mut Session) -> Result<Start, Failure> {
        let mut turn = Turn::new(model());
        turn.options = ai::CallOptions::with_adapter(Local(self.activity.clone(), self.loss));
        turn.options.cancellation = self.cancel.clone();
        let mut product = Notes(self.loss, self.activity.clone());
        let mut policy = Ledger(self.loss, self.activity.clone());
        let recorded = self.loss != Loss::BeforeSdk { recorded: false };
        let mut run = Run {
            session,
            product: &mut product,
            ui: self,
            approval_timeout: Duration::from_secs(10),
        };
        if recorded {
            run.start_recorded("one", "save", turn, &mut policy).await
        } else {
            run.start("one", "save", turn).await
        }
    }
}

#[async_trait::async_trait]
impl Interaction for Bridge {
    fn verify(&self) -> Result<(), Failure> {
        self.revoke_before_sdk();
        if self.loss == Loss::Replay && self.replay_seen.replace(true) {
            self.revoke();
        }
        // Injection only. Observe the newly durable prefix without a writer lock.
        if let Loss::BeforeDelivery(n) = self.loss
            && !self.activity.revoked.load(SeqCst)
        {
            let snap = Session::inspect(self.dir.path(), &self.binding)
                .unwrap()
                .unwrap();
            if snap.revision() == n {
                self.revoke();
            }
        }
        if self.activity.revoked.load(SeqCst) {
            Err(Failure::Policy)
        } else {
            Ok(())
        }
    }
    fn committed(&mut self, e: &Entry) {
        self.attempted = e.sequence;
        if self.loss == Loss::InDelivery(e.sequence) {
            self.revoke();
        }
        if self.verify().is_err() {
            return;
        }
        self.visible = e.sequence;
        if e.sequence == 4 {
            match self.loss {
                Loss::AfterDecision => self.revoke(),
                Loss::CancelAtDecision => self.cancel.cancel(),
                _ => {}
            }
        }
    }
    fn text(&mut self, _: &str) {
        assert!(!self.activity.revoked.load(SeqCst));
        if self.loss == Loss::InText {
            self.revoke();
        }
    }
    fn notice(&mut self, _: &str) {
        panic!("unexpected diagnostic")
    }
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        assert_eq!(e.sequence, 3);
        assert!(!self.activity.revoked.load(SeqCst));
        if let Loss::AtAnswer(answer) = self.loss {
            self.revoke();
            Some(answer)
        } else {
            Some(true)
        }
    }
}

fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}
struct Local(Arc<Activity>, Loss);
#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, ai::CallError> {
        self.0.preparations.fetch_add(1, SeqCst);
        assert!(!self.0.revoked.load(SeqCst));
        Ok(json!(matches!(
            input.context.messages.last(),
            Some(ai::Message::Tool { .. })
        )))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        use ai::{Part, Stop};
        self.0.sends.fetch_add(1, SeqCst);
        if body == true {
            if self.1 == Loss::BeforeText {
                self.0.revoked.store(true, SeqCst);
            }
            out.emit(Part::Text("done".into())).await?;
            if matches!(self.1, Loss::BeforeText | Loss::InText) {
                return std::future::pending().await;
            }
            out.emit(Part::Text("!".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: "edit".into(),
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
struct Ledger(Loss, Arc<Activity>);
impl Recording for Ledger {
    fn bind(&mut self, _: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        assert!(!self.1.revoked.load(SeqCst));
        self.1.binds.fetch_add(1, SeqCst);
        if self.0 == Loss::InBind {
            self.1.revoked.store(true, SeqCst);
        }
        Ok(self.1.clone())
    }
}
#[async_trait::async_trait]
impl ai::Recorder for Activity {
    fn finished(&self, _: ai::Outcome<'_>) {
        self.notifications.fetch_add(1, SeqCst);
    }

    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), ai::CallError> {
        assert!(!self.revoked.load(SeqCst));
        Ok(())
    }
}

#[tokio::test]
async fn effects_after_confirmed_approval_but_without_result_need_reconciliation() {
    for loss in [
        Loss::BeforeDelivery(4),
        Loss::InDelivery(4),
        Loss::AfterDecision,
        Loss::CancelAtDecision,
        Loss::DuringExecution(false),
        Loss::DuringExecution(true),
    ] {
        let mut bridge = Bridge::new(loss);
        let mut session = bridge.reopen();
        let result = bridge.drive(&mut session).await;
        assert!(
            matches!(&result, Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Unresolved)),
            "{loss:?}: {:?}",
            result.err()
        );
        let effects = usize::from(matches!(loss, Loss::DuringExecution(_)));
        assert_eq!(bridge.counts(), (1, effects));
        assert!(matches!(session.state(), State::Executing(_)));
        assert_eq!(session.since(0).unwrap().len(), 4);
        assert_eq!(
            bridge.attempted,
            if loss == Loss::BeforeDelivery(4) {
                3
            } else {
                4
            }
        );
        drop(session);
        let mut reopened = bridge.reopen();
        assert!(matches!(reopened.state(), State::Unresolved(_)));
        assert!(reopened.take_execution().is_err());
    }
}

#[tokio::test]
async fn hidden_results_are_durable_and_not_replayed() {
    for loss in [Loss::BeforeDelivery(5), Loss::InDelivery(5)] {
        let mut bridge = Bridge::new(loss);
        let mut session = bridge.reopen();
        assert!(
            matches!(bridge.drive(&mut session).await, Err(Failure::Policy)),
            "{loss:?}"
        );
        assert_eq!(bridge.counts(), (1, 1));
        assert_eq!(bridge.visible, 4);
        assert_eq!(
            bridge.attempted,
            if loss == Loss::BeforeDelivery(5) {
                4
            } else {
                5
            }
        );
        assert!(
            matches!(session.since(4).unwrap(),[Entry{action:Action::Result{content,failed:false,..},..}] if content=="saved")
        );
        drop(session);
        let mut reopened = bridge.reopen();
        assert_eq!(reopened.state(), &State::Idle);
        assert!(matches!(
            reopened.since(5).unwrap(),
            [Entry {
                action: Action::Interrupt,
                ..
            }]
        ));
        assert!(matches!(
            bridge.drive(&mut reopened).await,
            Err(Failure::Policy)
        ));
        bridge.activity = Arc::default();
        bridge.loss = Loss::Never;
        assert!(matches!(
            bridge.drive(&mut reopened).await,
            Ok(Start::Replayed(1))
        ));
        assert_eq!(bridge.counts(), (0, 0));
        assert!(reopened.since(6).unwrap().is_empty());
    }
}

#[tokio::test]
async fn loss_stops_the_original_turn_at_the_committed_prefix() {
    use Loss::*;
    for (loss, head, sends, effects) in [
        (BeforeDelivery(0), 0, 0, 0),
        (BeforeDelivery(1), 1, 0, 0),
        (InDelivery(1), 1, 0, 0),
        (InBind, 1, 0, 0),
        (InDelivery(2), 2, 1, 0),
        (DuringObservation, 2, 1, 0),
        (InDelivery(3), 3, 1, 0),
        (AtAnswer(true), 3, 1, 0),
        (AtAnswer(false), 3, 1, 0),
        (InDelivery(6), 6, 2, 1),
        (InDelivery(7), 7, 2, 1),
    ] {
        let mut bridge = Bridge::new(loss);
        let mut session = bridge.reopen();
        assert!(
            matches!(bridge.drive(&mut session).await, Err(Failure::Policy)),
            "{loss:?}"
        );
        assert_eq!(bridge.counts(), (sends, effects));
        assert_eq!(session.since(0).unwrap().len(), head);
    }
}

#[tokio::test]
async fn direct_caller_can_distinguish_hidden_result_from_unknown_effect() {
    for loss in [
        Loss::BeforeDelivery(5),
        Loss::InDelivery(5),
        Loss::BeforeDelivery(4),
        Loss::InDelivery(4),
    ] {
        let mut bridge = Bridge::new(loss);
        let mut session = bridge.reopen();
        let mut product = Notes(loss, bridge.activity.clone());
        let call = ToolCall {
            id: "edit".into(),
            name: "save".into(),
            arguments: json!({}),
        };
        session
            .apply(
                "begin",
                Action::Begin {
                    prompt: "save".into(),
                },
            )
            .unwrap();
        session
            .apply(
                "reply",
                Action::Assistant {
                    text: String::new(),
                    calls: vec![call_key(&product, &call).unwrap()],
                },
            )
            .unwrap();
        let cancel = Cancellation::new();
        let out = Run {
            session: &mut session,
            product: &mut product,
            ui: &mut bridge,
            approval_timeout: Duration::from_secs(10),
        }
        .handle(&call, &cancel)
        .await;
        let confirmed = matches!(loss, Loss::BeforeDelivery(5) | Loss::InDelivery(5));
        assert_eq!(
            out.unwrap_err(),
            if confirmed {
                Failure::Policy
            } else {
                Failure::Unresolved
            },
            "{loss:?}"
        );
        assert_eq!(bridge.counts(), (0, usize::from(confirmed)));
        assert_eq!(
            session.since(0).unwrap().len(),
            if confirmed { 5 } else { 4 }
        );
    }
}

#[tokio::test]
async fn revoke_on_a_stalled_stream_cancels_only_the_sample() {
    for loss in [Loss::BeforeText, Loss::InText] {
        let mut bridge = Bridge::new(loss);
        let mut session = bridge.reopen();
        let result = tokio::time::timeout(Duration::from_secs(3), bridge.drive(&mut session)).await;
        assert!(matches!(result, Ok(Err(Failure::Policy))));
        assert_eq!(bridge.counts(), (2, 1));
        assert!(!bridge.cancel.is_cancelled());
        assert!(session.since(5).unwrap().is_empty());
    }
}

#[tokio::test]
async fn replay_is_rechecked_before_returning_the_existing_receipt() {
    let mut bridge = Bridge::new(Loss::Never);
    let mut session = bridge.reopen();
    assert!(
        matches!(bridge.drive(&mut session).await,Ok(Start::Finished(r)) if r.exit == Exit::Complete)
    );
    assert!(matches!(
        session.since(6).unwrap(),
        [Entry {
            action: Action::Finish { success: true, .. },
            ..
        }]
    ));
    assert_eq!(bridge.visible, 7);
    bridge.loss = Loss::Replay;
    assert!(matches!(
        bridge.drive(&mut session).await,
        Err(Failure::Policy)
    ));
    assert_eq!(bridge.counts(), (2, 1));
    assert!(session.since(7).unwrap().is_empty());
}

#[tokio::test]
async fn permission_lost_after_preparation_stops_both_sdk_entry_paths() {
    for recorded in [false, true] {
        let mut bridge = Bridge::new(Loss::BeforeSdk { recorded });
        let mut session = bridge.reopen();
        let outcome = bridge.drive(&mut session).await;
        let activity = &bridge.activity;
        assert!(matches!(outcome, Err(Failure::Policy)));
        assert_eq!(activity.binds.load(SeqCst), usize::from(recorded));
        assert_eq!(activity.preparations.load(SeqCst), 0, "recorded={recorded}");
        assert_eq!(activity.notifications.load(SeqCst), 0);
        assert_eq!(bridge.counts(), (0, 0));
        assert!(activity.revoked.load(SeqCst));
        assert!(!bridge.cancel.is_cancelled());
        assert_eq!(bridge.visible, 1);
        assert!(matches!(
            session.since(0).unwrap(),
            [Entry {
                action: Action::Begin { .. },
                ..
            }]
        ));
    }
}
