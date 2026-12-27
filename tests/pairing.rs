use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Pairing, Part, Recorder},
    harness::{Action, Binding, Entry, Session, State, governance::*},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
    time::Duration,
};

fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn open() -> (tempfile::TempDir, Binding, Session) {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "test".into(),
        product: "board".into(),
        workspace: "local".into(),
        model: model().id().to_string(),
    };
    let session = Session::open(root.path(), binding.clone()).unwrap();
    (root, binding, session)
}

#[derive(Clone, Default)]
struct Probe {
    activity: Arc<Mutex<Vec<&'static str>>>,
    approve: bool,
}

impl Probe {
    fn mark(&self, name: &'static str) {
        self.activity.lock().unwrap().push(name);
    }
    fn log(&self) -> Vec<&'static str> {
        self.activity.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl Product for Probe {
    fn revision(&self) -> String {
        self.mark("revision");
        "board-v1".into()
    }
    fn instructions(&self) -> String {
        self.mark("instructions");
        "Ask before publishing".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        self.mark("tools");
        vec![ai::Tool {
            name: "publish".into(),
            description: "publish draft".into(),
            parameters: json!({"type":"object"}),
        }]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        self.mark("inspect");
        Request::Approval {
            summary: "publish draft".into(),
            version: "v1".into(),
        }
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        self.mark("perform");
        Err(Failure::Unresolved)
    }
}

#[async_trait::async_trait]
impl Interaction for Probe {
    fn committed(&mut self, _: &Entry) {
        self.mark("committed");
    }
    fn text(&mut self, _: &str) {
        self.mark("text");
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        self.mark("approval");
        Some(self.approve)
    }
}

impl Recording for Probe {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        self.mark(match (site.begin, site.head, site.round) {
            (1, 1, 1) => "bind-main",
            (1, 4, 2) => "bind-next",
            _ => return Err(Failure::Policy),
        });
        Ok(Arc::new(self.clone()))
    }
}

#[async_trait::async_trait]
impl Recorder for Probe {
    async fn record(&self, req: ai::Prepared<'_>) -> Result<(), CallError> {
        self.mark(match (req.attempt, req.body.as_str()) {
            (1, Some("publish")) => "record-main",
            (1, Some("declined")) => "record-next",
            (2, Some("declined")) => "record-retry",
            _ => return Err(CallError::Recording),
        });
        Ok(())
    }
    fn finished(&self, _: ai::Outcome<'_>) {
        self.mark("finished");
    }
}

#[async_trait::async_trait]
impl ai::Adapter for Probe {
    fn prepare(&self, req: ai::Request<'_>) -> Result<Value, CallError> {
        self.mark("prepare");
        let batch = match req.context.messages.as_slice() {
            [Message::User(title)] if title == "publish" => "publish",
            [Message::User(title)] if title == "standalone" => "standalone",
            [
                Message::User(title),
                Message::Assistant(reply),
                Message::Tool {
                    id,
                    failed: true,
                    content,
                },
            ] if title == "publish"
                && reply.calls.len() == 1
                && reply.calls[0].id == *id
                && id == "publication"
                && !content.is_empty() =>
            {
                "declined"
            }
            _ => return Err(CallError::InvalidInput),
        };
        if batch != "standalone" && req.generation.max_output_tokens != Some(173) {
            return Err(CallError::InvalidInput);
        }
        Ok(json!(batch))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.mark("send");
        if body == "publish" {
            out.emit(Part::ToolStart {
                index: 0,
                id: "publication".into(),
                name: "publish".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            return out.emit(Part::End(ai::Stop::ToolUse)).await;
        }
        if body == "declined" && !self.log().contains(&"transient") {
            self.mark("transient");
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

#[derive(Clone, Copy, Debug)]
enum Mode {
    Plain,
    Fixed,
    PerSample,
}
const MODES: [Mode; 3] = [Mode::Plain, Mode::Fixed, Mode::PerSample];

fn turn(mode: Mode, probe: &Probe) -> Turn {
    let mut t = Turn::new(model());
    t.options = ai::CallOptions::with_adapter(probe.clone());
    t.options.max_attempts = 2;
    t.options.generation.max_output_tokens = Some(173);
    if matches!(mode, Mode::Fixed) {
        t.options.recorder = Some(Arc::new(probe.clone()));
    }
    t
}

async fn submit(
    session: &mut Session,
    probe: &Probe,
    mode: Mode,
    t: Turn,
    op: &str,
    prompt: &str,
) -> Result<Start, Failure> {
    let mut run = Run {
        session,
        product: &mut probe.clone(),
        ui: &mut probe.clone(),
        approval_timeout: Duration::from_secs(30),
    };
    match mode {
        Mode::PerSample => run.start_recorded(op, prompt, t, &mut probe.clone()).await,
        _ => run.start(op, prompt, t).await,
    }
}

async fn rejected(session: &mut Session, probe: &Probe, mode: Mode, t: Turn, op: &str) {
    let log = session.since(0).unwrap().to_owned();
    let state = session.state().clone();
    let before = probe.log();
    let result = submit(session, probe, mode, t, op, "publish").await;
    assert!(
        matches!(result, Err(Failure::Policy)),
        "{mode:?} must reject before admission, new entries={}, callbacks={:?}",
        session.since(log.len() as u64).unwrap().len(),
        &probe.log()[before.len()..]
    );
    assert_eq!(probe.log(), before);
    assert_eq!(session.since(0).unwrap(), log);
    assert_eq!(session.state(), &state);
}

#[tokio::test]
async fn reject_before_admission() {
    for mode in MODES {
        let (_root, _, mut session) = open();
        let probe = Probe::default();
        let mut t = turn(mode, &probe);
        t.options.pairing = Pairing::DropUnpaired;
        rejected(&mut session, &probe, mode, t.clone(), "issue").await;
        t.include_history = true;
        t.options.cancellation.cancel();
        rejected(&mut session, &probe, mode, t, "issue").await;
    }
}

#[tokio::test]
async fn strict_after_correction_retains_refusal_and_retries_only_sampling() {
    for mode in MODES {
        let (root, binding, mut session) = open();
        let probe = Probe::default();
        let mut t = turn(mode, &probe);
        assert_eq!(t.options.pairing, Pairing::Strict);
        let (tx, mut trace) = tokio::sync::mpsc::channel(32);
        t.options.trace = Some(tx);
        t.options.pairing = Pairing::DropUnpaired;
        rejected(&mut session, &probe, mode, t.clone(), "issue").await;
        t.options.pairing = Pairing::Strict;
        let Ok(Start::Finished(report)) =
            submit(&mut session, &probe, mode, t.clone(), "issue", "publish").await
        else {
            panic!("corrected request not admitted");
        };
        assert_eq!(
            (report.exit, report.turns, report.tools),
            (Exit::Complete, 2, 1)
        );
        let log = session.since(0).unwrap().to_owned();
        assert_eq!(log.len(), 6);
        assert!(matches!(
            &log[3].action,
            Action::Decide {
                approve: false,
                proposal: 3,
                ..
            }
        ));
        assert!(matches!(
            &log[5].action,
            Action::Finish { success: true, .. }
        ));
        let activity = probe.log();
        let events: Vec<_> = activity
            .iter()
            .copied()
            .filter(|s| matches!(*s, "approval" | "perform" | "prepare" | "send"))
            .collect();
        assert_eq!(
            events,
            [
                "prepare", "send", "approval", "prepare", "send", "prepare", "send"
            ]
        );
        let records: Vec<_> = activity
            .iter()
            .copied()
            .filter(|s| s.starts_with("record") || s.starts_with("bind"))
            .collect();
        let expected: &[&str] = match mode {
            Mode::Plain => &[],
            Mode::Fixed => &["record-main", "record-next", "record-retry"],
            Mode::PerSample => &[
                "bind-main",
                "record-main",
                "bind-next",
                "record-next",
                "record-retry",
            ],
        };
        assert_eq!(records, expected);
        let mut sends = Vec::new();
        while let Ok(event) = trace.try_recv() {
            if event.stage == ai::Stage::Sending {
                sends.push((event.call_id, event.attempt));
            }
        }
        assert_eq!(sends.len(), 3);
        assert_ne!(sends[0].0, sends[1].0);
        assert_eq!(sends[1].0, sends[2].0);
        assert_eq!((sends[0].1, sends[1].1, sends[2].1), (1, 1, 2));
        drop(session);
        let mut reopened = Session::open(root.path(), binding).unwrap();
        assert_eq!(reopened.since(0).unwrap(), log);
        t.include_history = true;
        let mut bad = t.clone();
        bad.options.pairing = Pairing::DropUnpaired;
        rejected(&mut reopened, &probe, mode, bad, "issue").await;
        assert!(matches!(
            submit(&mut reopened, &probe, mode, t.clone(), "issue", "publish").await,
            Ok(Start::Replayed(1))
        ));
        assert!(matches!(
            submit(&mut reopened, &probe, mode, t, "issue", "changed").await,
            Err(Failure::Duplicate)
        ));
        assert_eq!(probe.log(), activity);
        assert_eq!(reopened.since(0).unwrap(), log);
    }
}

#[tokio::test]
async fn unknown_effect_remains_blocked_after_reopening() {
    let (root, binding, mut session) = open();
    let probe = Probe {
        approve: true,
        ..Default::default()
    };
    let mode = Mode::PerSample;
    let Ok(Start::Finished(report)) = submit(
        &mut session,
        &probe,
        mode,
        turn(mode, &probe),
        "issue",
        "publish",
    )
    .await
    else {
        panic!("missing report");
    };
    assert_eq!(report.exit, Exit::Failed(Failure::Unresolved));
    assert_eq!(probe.log().iter().filter(|s| **s == "perform").count(), 1);
    assert_eq!(probe.log().iter().filter(|s| **s == "send").count(), 1);
    let log = session.since(0).unwrap().to_vec();
    assert!(matches!(log.last().unwrap().action, Action::Interrupt));
    drop(session);
    let mut reopened = Session::open(root.path(), binding).unwrap();
    assert_eq!(reopened.since(0).unwrap(), log);
    assert!(matches!(reopened.state(), State::Unresolved(_)));
    for mode in MODES {
        let mut t = turn(mode, &probe);
        t.include_history = true;
        rejected(&mut reopened, &probe, mode, t.clone(), "retry").await;
        let activity = probe.log();
        let unresolved = reopened.state().clone();
        assert!(matches!(
            submit(&mut reopened, &probe, mode, t.clone(), "issue", "publish").await,
            Ok(Start::Replayed(1))
        ));
        assert_eq!(probe.log(), activity);
        assert_eq!(reopened.since(0).unwrap(), log);
        assert_eq!(reopened.state(), &unresolved);
        t.options.pairing = Pairing::DropUnpaired;
        rejected(&mut reopened, &probe, mode, t.clone(), "retry").await;
        rejected(&mut reopened, &probe, mode, t, "issue").await;
    }
}

#[tokio::test]
async fn standalone_sdk_repair_stays_explicit() {
    let probe = Probe::default();
    let mut input = ai::Context::user("standalone");
    input.messages.push(Message::Tool {
        id: "orphan".into(),
        content: "not in session".into(),
        failed: false,
    });
    let mut options = ai::CallOptions::with_adapter(probe.clone());
    assert_eq!(
        ai::complete(&model(), input.clone(), options.clone())
            .await
            .unwrap_err(),
        CallError::InvalidInput
    );
    assert!(probe.log().is_empty());
    options.pairing = Pairing::DropUnpaired;
    let reply = ai::complete(&model(), input, options).await.unwrap();
    assert_eq!((reply.text.as_str(), reply.repairs), ("ok", 1));
    assert_eq!(probe.log(), ["prepare", "send"]);
}

#[tokio::test]
async fn strict_keeps_dual_recorders_invalid_and_honours_cancellation() {
    let (_root, _, mut session) = open();
    let probe = Probe::default();
    let mode = Mode::PerSample;
    let mut both = turn(Mode::Fixed, &probe);
    rejected(&mut session, &probe, mode, both.clone(), "issue").await;
    both.options.pairing = Pairing::DropUnpaired;
    rejected(&mut session, &probe, mode, both, "issue").await;
    let t = turn(mode, &probe);
    t.options.cancellation.cancel();
    let Ok(Start::Finished(report)) =
        submit(&mut session, &probe, mode, t, "issue", "publish").await
    else {
        panic!("missing cancellation report");
    };
    assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
    assert_eq!(report.turns, 0);
    assert_eq!(session.state(), &State::Idle);
    let log = session.since(0).unwrap();
    assert_eq!(log.len(), 2);
    assert!(matches!(log[0].action, Action::Begin { .. }));
    assert!(matches!(
        log[1].action,
        Action::Finish { success: false, .. }
    ));
    assert!(
        !probe
            .log()
            .iter()
            .any(|s| matches!(*s, "bind-main" | "send" | "prepare" | "perform"))
    );
}

struct Excerpts;

#[async_trait::async_trait]
impl ai::Adapter for Excerpts {
    fn supports_assistant_text(&self) -> bool {
        true
    }

    fn prepare(&self, req: ai::Request<'_>) -> Result<Value, CallError> {
        let mut expected = Vec::new();
        for i in 1..5 {
            expected.push(Message::User(format!("q{i}")));
            expected.push(Message::AssistantText(format!("a{i}")));
        }
        expected.push(Message::User("next".into()));
        if req.context.messages != expected {
            return Err(CallError::InvalidInput);
        }
        Ok(json!({"pairs":4}))
    }

    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        if body != &json!({"pairs":4}) {
            return Err(CallError::InvalidInput);
        }
        out.emit(Part::Text("continued".into())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

#[tokio::test]
async fn strict_history_selects_successes_and_preserves_interrupted_batch_on_disk() {
    let (root, binding, mut session) = open();
    for i in 0..5 {
        let actions = [
            Action::Begin {
                prompt: format!("q{i}"),
            },
            Action::Assistant {
                text: format!("a{i}"),
                calls: vec![],
            },
            Action::Finish {
                success: true,
                reason: "done".into(),
            },
        ];
        for (index, action) in actions.into_iter().enumerate() {
            session
                .apply(&format!("history/{i}/{index}"), action)
                .unwrap();
        }
    }
    let probe = Probe::default();
    let tool = ai::ToolCall {
        id: "unused".into(),
        name: "publish".into(),
        arguments: json!({}),
    };
    let key = call_key(&probe, &tool).unwrap();
    session
        .apply(
            "discarded",
            Action::Begin {
                prompt: "excluded".into(),
            },
        )
        .unwrap();
    session
        .apply(
            "incomplete",
            Action::Assistant {
                text: "excluded".into(),
                calls: vec![key],
            },
        )
        .unwrap();
    // 已提交请求，执行尚未开始。重开中断本轮，区别于已批准但结果未知。
    drop(session);
    let mut session = Session::open(root.path(), binding.clone()).unwrap();
    let original = session.since(0).unwrap().to_vec();
    assert!(matches!(original.last().unwrap().action, Action::Interrupt));
    assert_eq!(session.state(), &State::Idle);
    let mut t = Turn::new(model());
    t.options = ai::CallOptions::with_adapter(Excerpts);
    t.include_history = true;
    let Ok(Start::Finished(report)) =
        submit(&mut session, &probe, Mode::Plain, t, "new", "next").await
    else {
        panic!("no history report");
    };
    assert_eq!(
        (report.exit, report.turns, report.tools),
        (Exit::Complete, 1, 0)
    );
    drop(session);
    let session = Session::open(root.path(), binding).unwrap();
    let all = session.since(0).unwrap();
    assert_eq!(&all[..original.len()], original);
    assert_eq!(all.len(), original.len() + 3);
    assert!(
        matches!(&all[original.len()+1].action,Action::Assistant{text,calls} if text=="continued" && calls.is_empty())
    );
}

#[tokio::test]
async fn invalid_pairing_precedes_writer_verification() {
    for mode in MODES {
        let (root, _, mut session) = open();
        let probe = Probe::default();
        let mut t = turn(mode, &probe);
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o500)).unwrap();
        t.options.pairing = Pairing::DropUnpaired;
        let bad = submit(&mut session, &probe, mode, t.clone(), "issue", "publish").await;
        t.options.pairing = Pairing::Strict;
        let strict = submit(&mut session, &probe, mode, t, "issue", "publish").await;
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(0o700)).unwrap();

        assert!(matches!(bad, Err(Failure::Policy)));
        assert!(matches!(strict, Err(Failure::Storage)));
        assert!(probe.log().is_empty());
        assert!(session.since(0).unwrap().is_empty());
        assert_eq!(session.state(), &State::Idle);
    }
}
