use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part},
    harness::{Action, Binding, Entry, Session, State, governance::*},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[derive(Debug, PartialEq, Eq, Clone)]
enum Event {
    Bind(u64, u64, u16),
    Prepare,
    Record(u16, u16),
    Send,
    Loan,
    Saved(u64),
}
use Event::*;

#[derive(Clone, Default)]
struct Trace(Arc<Mutex<Vec<Event>>>);
impl Trace {
    fn push(&self, e: Event) {
        self.0.lock().unwrap().push(e);
    }
    fn events(&self) -> Vec<Event> {
        self.0.lock().unwrap().clone()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Allow,
    NoStorage,
    RefuseRetry,
}

struct Ledger {
    binding: Binding,
    model: ai::Model,
    trace: Trace,
    mode: Mode,
    calls: Vec<Arc<Attempt>>,
}

impl Recording for Ledger {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        assert_eq!(site.binding, &self.binding);
        assert_eq!(site.model, &self.model);
        assert_eq!(site.product_revision, "library-v3");
        self.trace.push(Bind(site.begin, site.head, site.round));
        if site.round == 2 && self.mode == Mode::NoStorage {
            return Err(Failure::Storage);
        }
        let call = Arc::new(Attempt {
            id: OnceLock::new(),
            round: site.round,
            trace: self.trace.clone(),
            mode: self.mode,
        });
        self.calls.push(call.clone());
        Ok(call)
    }
}

struct Attempt {
    id: OnceLock<String>,
    round: u16,
    trace: Trace,
    mode: Mode,
}

#[async_trait::async_trait]
impl ai::Recorder for Attempt {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        assert!(!p.call_id.is_empty());
        assert_eq!(self.id.get_or_init(|| p.call_id.into()), p.call_id);
        match input.context.messages.as_slice() {
            [Message::User(text)] if self.round == 1 => assert_eq!(p.body, text.as_str()),
            [
                Message::User(prompt),
                Message::Assistant(reply),
                Message::Tool {
                    id,
                    content,
                    failed: false,
                },
            ] if self.round == 2 => {
                assert_eq!(prompt, "借阅昆虫记");
                assert_eq!(reply.calls[0].id, *id);
                assert_eq!(content, "借出成功");
                assert_eq!(p.body, content.as_str());
            }
            _ => return Err(CallError::Recording),
        }
        self.trace.push(Record(self.round, p.attempt));
        if self.mode == Mode::RefuseRetry && p.attempt == 2 {
            return Err(CallError::Recording);
        }
        Ok(())
    }
}

struct Local {
    trace: Trace,
    busy: AtomicBool,
}

#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        self.trace.push(Prepare);
        match input.context.messages.last() {
            Some(Message::User(text) | Message::Tool { content: text, .. }) => Ok(json!(text)),
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.trace.push(Send);
        if body == "借阅昆虫记" {
            out.emit(Part::ToolStart {
                index: 0,
                id: "loan-1".into(),
                name: "borrow".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            return out.emit(Part::End(ai::Stop::ToolUse)).await;
        }
        if body == "借出成功" && self.busy.swap(false, Ordering::SeqCst) {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("好的".into())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

struct Library(Trace);
#[async_trait::async_trait]
impl Product for Library {
    fn instructions(&self) -> String {
        "借阅昆虫记".into()
    }
    fn revision(&self) -> String {
        "library-v3".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "borrow".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, c: &ai::ToolCall) -> Request {
        assert_eq!(c.name, "borrow");
        Request::Approval {
            summary: self.instructions(),
            version: "copy-1".into(),
        }
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        version: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        assert_eq!(version, "copy-1");
        self.0.push(Loan);
        Ok(Outcome {
            content: "借出成功".into(),
            failed: false,
        })
    }
}
struct Owner(Trace);
#[async_trait::async_trait]
impl Interaction for Owner {
    fn committed(&mut self, e: &Entry) {
        if let Action::Result {
            content,
            failed: false,
            ..
        } = &e.action
        {
            assert_eq!(content, "借出成功");
            self.0.push(Saved(e.sequence));
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(true)
    }
}

async fn borrow(mode: Mode) {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let binding = Binding {
        session: "reader".into(),
        product: "library".into(),
        workspace: "desk".into(),
        model: model.id().to_string(),
    };
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut session = Session::open(dir.path(), binding.clone()).unwrap();
    let trace = Trace::default();
    let mut ledger = Ledger {
        binding,
        model: model.clone(),
        trace: trace.clone(),
        mode,
        calls: vec![],
    };
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Local {
        trace: trace.clone(),
        busy: AtomicBool::new(true),
    });
    turn.options.max_attempts = 3;
    let mut run = Run {
        session: &mut session,
        product: &mut Library(trace.clone()),
        ui: &mut Owner(trace.clone()),
        approval_timeout: Duration::from_secs(30),
    };
    let Start::Finished(report) = run
        .start_recorded("borrow", "借阅昆虫记", turn.clone(), &mut ledger)
        .await
        .unwrap()
    else {
        panic!("首次受理被判为重放")
    };
    let expected = match mode {
        Mode::Allow => Exit::Complete,
        Mode::NoStorage => Exit::Failed(Failure::Storage),
        Mode::RefuseRetry => Exit::Failed(Failure::Model(CallError::Recording)),
    };
    assert_eq!(report.exit, expected);
    assert_eq!(report.tools, 1);
    assert_eq!(report.turns, if mode == Mode::NoStorage { 1 } else { 2 });
    assert_eq!(run.session.state(), &State::Idle);
    // Begin、Assistant、Propose、Decide、Result。第二次采样时只有三条模型消息。
    let mut events = vec![
        Bind(1, 1, 1),
        Prepare,
        Record(1, 1),
        Send,
        Loan,
        Saved(5),
        Bind(1, 5, 2),
    ];
    if mode != Mode::NoStorage {
        events.extend([Prepare, Record(2, 1), Send, Prepare, Record(2, 2)]);
        assert_ne!(ledger.calls[0].id.get(), ledger.calls[1].id.get());
    }
    if mode == Mode::Allow {
        events.push(Send);
    }
    assert_eq!(trace.events(), events);
    let log = run.session.since(0).unwrap();
    assert!(matches!(
        &log[4].action,
        Action::Result { failed: false, .. }
    ));
    assert!(
        matches!(log.last().unwrap().action,Action::Finish{success,..} if success == (mode == Mode::Allow))
    );
    let next = log.last().unwrap().sequence + 1;

    // 即使借出后记录失败，重复受理也不能再次借出。
    assert!(matches!(
        run.start_recorded("borrow", "借阅昆虫记", turn.clone(), &mut ledger)
            .await
            .unwrap(),
        Start::Replayed(1)
    ));
    assert_eq!(trace.events(), events);
    assert!(run.session.since(next - 1).unwrap().is_empty());

    let Start::Finished(second) = run
        .start_recorded("thanks", "谢谢", turn, &mut ledger)
        .await
        .unwrap()
    else {
        panic!("新任务被判为重放")
    };
    assert_eq!(second.exit, Exit::Complete);
    events.extend([Bind(next, next, 1), Prepare, Record(1, 1), Send]);
    assert_eq!(trace.events(), events);
}

#[tokio::test]
async fn retry_shares_one_binding_after_approved_tool_and_new_task_restarts_rounds() {
    borrow(Mode::Allow).await;
}

#[tokio::test]
async fn failed_binding_after_loan_stops_before_prepare_and_replay_preserves_loan() {
    borrow(Mode::NoStorage).await;
}

#[tokio::test]
async fn denied_retry_neither_sends_nor_retries_again() {
    borrow(Mode::RefuseRetry).await;
}
