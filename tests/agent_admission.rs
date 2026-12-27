//! A sample can lose permission after a recorder was bound.
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::sync::Notify;

#[derive(Debug, PartialEq, Eq, Clone)]
enum Step {
    Bound(u16),
    Check,
    Prepared(bool),
    Recorded(u16),
    Sent,
    Finished(u16),
}

#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<Step>>>);
impl Log {
    fn push(&self, step: Step) {
        self.0.lock().unwrap().push(step);
    }
    fn verify(&self, expected: &[Step]) {
        assert_eq!(*self.0.lock().unwrap(), expected);
        assert_eq!(Arc::strong_count(&self.0), 1);
    }
}

#[async_trait::async_trait]
impl Recorder for Log {
    async fn record(&self, attempt: Prepared<'_>) -> Result<(), CallError> {
        self.push(Step::Recorded(attempt.attempt));
        Ok(())
    }
    fn finished(&self, outcome: Outcome<'_>) {
        self.push(Step::Finished(outcome.attempts));
    }
}

struct Library {
    log: Log,
    lookup: bool,
    stall: Option<Arc<Notify>>,
}
#[async_trait::async_trait]
impl Adapter for Library {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, req: Request<'_>) -> Result<Value, CallError> {
        self.log.push(Step::Prepared(req.streaming));
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.log.push(Step::Sent);
        if let Some(entered) = &self.stall {
            entered.notify_one();
            return std::future::pending().await;
        }
        if self.lookup {
            out.emit(Part::ToolStart {
                index: 0,
                id: "check".into(),
                name: "lookup".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            return out.emit(Part::End(Stop::ToolUse)).await;
        }
        if !self.log.0.lock().unwrap().contains(&Step::Recorded(3)) {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("open".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

fn writer(stream: bool) -> Model {
    let data = include_str!("../data/lab.json")
        .replace("\"stream\": true", &format!("\"stream\": {stream}"));
    let catalog = CatalogLayers {
        user: &[&data],
        project: &[],
    }
    .build()
    .unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    assert_eq!(model.capabilities().stream, stream);
    model.clone()
}

#[derive(Default)]
struct Desk {
    log: Log,
    stream: bool,
    local: Cancellation,
    stop: Option<Cancellation>,
    refusal: Option<Failure>,
    invalid: bool,
    exhaust: bool,
    unrecorded: bool,
    previews: usize,
    history: Vec<Message>,
    follow: bool,
    lookup: bool,
    stall: Option<Arc<Notify>>,
    pending: bool,
    proposed: Option<Report>,
    cleanup_error: Option<Failure>,
}

#[async_trait::async_trait]
impl Host for Desk {
    async fn accept_input(&mut self, kind: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        if kind == InputKind::FollowUp && std::mem::take(&mut self.follow) {
            self.history.push(Message::User("new question".into()));
            return Ok(true);
        }
        Ok(false)
    }
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        let mut options = CallOptions::with_adapter(Library {
            log: self.log.clone(),
            lookup: self.lookup,
            stall: self.stall.clone(),
        });
        options.cancellation = self.local.clone();
        options.max_attempts = if self.invalid { 0 } else { 3 };
        if !self.unrecorded {
            options.recorder = Some(Arc::new(self.log.clone()));
            self.log.push(Step::Bound(turn));
        }
        let mut context = Context::user("private-marker");
        context.messages.extend(self.history.clone());
        if self.lookup {
            context.tools.push(Tool {
                name: "lookup".into(),
                description: "catalog".into(),
                parameters: json!({"type":"object"}),
            });
        }
        if self.exhaust {
            exhaust_budget().await;
        }
        Ok(Sample {
            model: writer(self.stream),
            context,
            options,
        })
    }
    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.log.push(Step::Check);
        if let Some(token) = &self.stop {
            token.cancel();
        }
        self.refusal.clone().map_or(Ok(()), Err)
    }
    fn display(&mut self, _: Event) {
        self.previews += 1;
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.history.push(reply.clone().into());
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        assert_eq!(call.id, "check");
        self.history.push(Message::Tool {
            id: call.id.clone(),
            content: "pending".into(),
            failed: false,
        });
        self.pending = true;
        self.refusal = Some(Failure::Policy);
        Ok(Control::Continue)
    }
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        if self.pending { Some(self) } else { None }
    }
}
#[async_trait::async_trait]
impl PendingWork for Desk {
    async fn wait(&mut self, _: &Cancellation) -> Result<(), Failure> {
        panic!("not at a final reply")
    }
    async fn settle(&mut self, proposed: &Report, _: &Cancellation) -> Result<(), Failure> {
        assert_eq!(Arc::strong_count(&self.log.0), 1);
        assert!(self.proposed.replace(proposed.clone()).is_none());
        self.pending = self.cleanup_error.is_some();
        self.cleanup_error.clone().map_or(Ok(()), Err)
    }
}

// A decorator must delegate the new method, even when it only wraps display.
struct Quiet<'a>(&'a mut Desk);
#[async_trait::async_trait]
impl Host for Quiet<'_> {
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        self.0.pending_work()
    }
    async fn accept_input(
        &mut self,
        kind: InputKind,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        self.0.accept_input(kind, cancel).await
    }
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        self.0.prepare(turn).await
    }
    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.0.admit_sample()
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.0.commit(reply).await
    }
    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        self.0.execute(call, cancel).await
    }
}

fn refused(reason: Failure) -> Report {
    Report {
        turns: 0,
        tools: 0,
        exit: Exit::Failed(reason),
    }
}

async fn phases(mut monitor: RunMonitor, report: &Report) -> Vec<Phase> {
    let mut phases = Vec::new();
    while let Some(event) = monitor.next().await {
        assert!(!format!("{event:?}").contains("private-marker"));
        assert!(event.turns <= report.turns && event.tools <= report.tools);
        phases.push(event.phase);
    }
    assert_eq!(monitor.snapshot().turns, report.turns);
    assert_eq!(monitor.snapshot().tools, report.tools);
    phases
}

#[tokio::test]
async fn denial_precedes_preflight_and_keeps_observers_content_free() {
    for entry in [EntryPoint::Run, EntryPoint::AfterReply] {
        for stream in [false, true] {
            for invalid in [false, true] {
                check_denial(entry, stream, invalid).await;
            }
        }
    }
}

async fn check_denial(entry: EntryPoint, stream: bool, invalid: bool) {
    let follow = entry == EntryPoint::AfterReply;
    let mut desk = Desk {
        stream,
        invalid,
        follow,
        refusal: Some(Failure::Policy),
        ..Default::default()
    };
    if follow {
        desk.history.push(Message::AssistantText("prior".into()));
    }
    let (driver, monitor) = observe(&mut desk, Limits::default(), Cancellation::new(), entry);
    let report = driver.await;
    assert_eq!(report, refused(Failure::Policy));
    let mut expected = vec![Phase::Ready, Phase::Started];
    if follow {
        expected.push(Phase::InputCommitted(InputKind::FollowUp));
    }
    expected.extend([Phase::Preparing, Phase::Finished(report.exit.clone())]);
    assert_eq!(phases(monitor, &report).await, expected);
    desk.log.verify(&[Step::Bound(1), Step::Check]);
    assert_eq!(desk.previews, 0);
    assert_eq!(desk.history.len(), 2 * usize::from(follow));
}

#[tokio::test]
async fn wrapper_rechecks_without_a_recorder() {
    let mut desk = Desk {
        unrecorded: true,
        history: vec![Message::AssistantText("prior".into())],
        refusal: Some(Failure::Policy),
        ..Default::default()
    };
    let idle = continue_after_reply(
        &mut Quiet(&mut desk),
        Limits::default(),
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        idle,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Complete
        }
    );
    desk.log.verify(&[]);
    desk.follow = true;
    let report = continue_after_reply(
        &mut Quiet(&mut desk),
        Limits::default(),
        Cancellation::new(),
    )
    .await;
    assert_eq!(report, refused(Failure::Policy));
    desk.log.verify(&[Step::Check]);
}

#[tokio::test]
async fn cancellation_before_and_during_admission() {
    for local in [true, false] {
        for refusal in [
            None,
            Some(Failure::Policy),
            Some(Failure::Storage),
            Some(Failure::Cancelled),
        ] {
            let mut desk = Desk {
                refusal: refusal.clone(),
                ..Default::default()
            };
            let signal = Cancellation::new();
            desk.stop = Some(if local {
                desk.local.clone()
            } else {
                signal.clone()
            });
            let report = run(&mut desk, Limits::default(), signal.clone()).await;
            assert_eq!(report, refused(refusal.unwrap_or(Failure::Cancelled)));
            assert_eq!(desk.local.is_cancelled(), local);
            assert_ne!(signal.is_cancelled(), local);
            desk.log.verify(&[Step::Bound(1), Step::Check]);
        }
    }
    let mut desk = Desk::default();
    desk.local.cancel();
    let report = run(&mut desk, Limits::default(), Cancellation::new()).await;
    assert_eq!(report, refused(Failure::Cancelled));
    desk.log.verify(&[Step::Bound(1)]);
}

#[tokio::test]
async fn admitted_invalid_sample_counts_once() {
    let mut desk = Desk {
        invalid: true,
        ..Default::default()
    };
    let report = run(&mut desk, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report.exit,
        Exit::Failed(Failure::Model(CallError::InvalidInput))
    );
    assert_eq!(report.turns, 1);
    desk.log.verify(&[Step::Bound(1), Step::Check]);
}

#[tokio::test]
async fn retries_share_one_sample_and_one_check() {
    use Step::*;
    for stream in [false, true] {
        let mut desk = Desk {
            stream,
            ..Default::default()
        };
        let report = run(&mut desk, Limits::default(), Cancellation::new()).await;
        assert_eq!(
            report,
            Report {
                turns: 1,
                tools: 0,
                exit: Exit::Complete
            }
        );
        assert_eq!(desk.previews > 0, stream);
        assert!(
            matches!(desk.history.as_slice(), [Message::Assistant(reply)] if reply.text=="open")
        );
        desk.log.verify(&[
            Bound(1),
            Check,
            Prepared(stream),
            Recorded(1),
            Sent,
            Prepared(stream),
            Recorded(2),
            Sent,
            Prepared(stream),
            Recorded(3),
            Sent,
            Finished(3),
        ]);
    }
}

#[tokio::test]
async fn tool_receipt_survives_denied_continuation() {
    use Step::*;
    for cleanup_error in [None, Some(Failure::Unresolved)] {
        let mut desk = Desk {
            lookup: true,
            cleanup_error: cleanup_error.clone(),
            ..Default::default()
        };
        let (driver, monitor) = observe(
            &mut desk,
            Limits::default(),
            Cancellation::new(),
            EntryPoint::Run,
        );
        let report = driver.await;
        let proposed = Report {
            turns: 1,
            tools: 1,
            exit: Exit::Failed(Failure::Policy),
        };
        assert_eq!(desk.proposed.as_ref(), Some(&proposed));
        assert_eq!(desk.pending, cleanup_error.is_some());
        assert_eq!(
            report,
            Report {
                exit: Exit::Failed(cleanup_error.unwrap_or(Failure::Policy)),
                ..proposed
            }
        );
        assert!(
            matches!(desk.history.as_slice(), [Message::Assistant(_),Message::Tool{id,..}] if id=="check")
        );
        desk.log.verify(&[
            Bound(1),
            Check,
            Prepared(false),
            Recorded(1),
            Sent,
            Finished(1),
            Bound(2),
            Check,
        ]);
        assert_eq!(
            phases(monitor, &report).await,
            [
                Phase::Ready,
                Phase::Started,
                Phase::Preparing,
                Phase::Sampling,
                Phase::ReplyCommitted(Stop::ToolUse),
                Phase::ToolDispatched,
                Phase::ToolReturned(Ok(Control::Continue)),
                Phase::Preparing,
                Phase::Settling,
                Phase::Finished(report.exit)
            ]
        );
    }
}

// Fail explicitly if run outside a budgeted task or if the runtime changes.
async fn exhaust_budget() {
    for _ in 0..4096 {
        if !tokio::task::coop::has_budget_remaining() {
            return;
        }
        tokio::task::consume_budget().await;
    }
    panic!("cooperative budget did not run out");
}

#[derive(Debug)]
struct FirstPoll {
    steps: Vec<Step>,
    phase: Phase,
    ready: bool,
    report: Report,
}

// Use a spawned task on one thread. The SDK worker cannot run until we yield.
async fn probe(mut desk: Desk) -> FirstPoll {
    use std::{future::poll_fn, pin::pin, task::Poll};
    desk.exhaust = true;
    let signal = Cancellation::new();
    let log = desk.log.clone();
    let sample_source = desk.local.clone();
    let local_stop = desk.stop.is_some();
    let (driver, monitor) = observe(
        &mut desk,
        Limits::default(),
        signal.clone(),
        EntryPoint::Run,
    );
    let mut driver = pin!(driver);
    let first = poll_fn(|cx| Poll::Ready(driver.as_mut().poll(cx))).await;
    assert!(!tokio::task::coop::has_budget_remaining());
    let steps = log.0.lock().unwrap().clone();
    let phase = monitor.snapshot().phase;
    let ready = first.is_ready();
    let report = match first {
        Poll::Ready(report) => report,
        Poll::Pending => {
            signal.cancel();
            driver.await
        }
    };
    assert_eq!(sample_source.is_cancelled(), local_stop);
    FirstPoll {
        steps,
        phase,
        ready,
        report,
    }
}

async fn under_load(desk: Desk) -> FirstPoll {
    let (stream, invalid) = (desk.stream, desk.invalid);
    let poll = tokio::spawn(probe(desk)).await.unwrap();
    eprintln!("stream={stream} invalid={invalid} {poll:?}");
    poll
}

async fn check_first_poll(stream: bool, invalid: bool) {
    let poll = under_load(Desk {
        stream,
        invalid,
        ..Default::default()
    })
    .await;
    if invalid {
        assert_eq!(poll.steps, [Step::Bound(1), Step::Check]);
        assert!(poll.ready);
        let exit = Exit::Failed(Failure::Model(CallError::InvalidInput));
        assert_eq!(poll.phase, Phase::Finished(exit.clone()));
        assert_eq!(
            poll.report,
            Report {
                turns: 1,
                tools: 0,
                exit
            }
        );
    } else {
        assert_eq!(poll.phase, Phase::Sampling);
        assert!(!poll.ready);
        assert_eq!(
            poll.steps,
            [Step::Bound(1), Step::Check, Step::Prepared(stream)]
        );
        assert_eq!(
            poll.report,
            Report {
                turns: 1,
                tools: 0,
                exit: Exit::Failed(Failure::Cancelled)
            }
        );
    }
}

#[tokio::test]
async fn starts_stream_before_a_budget_yield() {
    check_first_poll(true, false).await;
}

#[tokio::test]
async fn starts_complete_before_a_budget_yield() {
    check_first_poll(false, false).await;
}

#[tokio::test]
async fn stream_preflight_before_a_budget_yield() {
    check_first_poll(true, true).await;
}

#[tokio::test]
async fn complete_preflight_before_a_budget_yield() {
    check_first_poll(false, true).await;
}

#[tokio::test]
async fn cancellation_during_check_stops_before_a_budget_yield() {
    let local = Cancellation::new();
    let poll = under_load(Desk {
        stop: Some(local.clone()),
        local,
        ..Default::default()
    })
    .await;
    assert_eq!(poll.steps, [Step::Bound(1), Step::Check]);
    assert!(poll.ready);
    assert_eq!(poll.report, refused(Failure::Cancelled));
}

#[tokio::test]
async fn cancellation_alone_wakes_a_stalled_driver() {
    use Step::*;
    use tokio::time::{Duration, timeout};
    for stream in [false, true] {
        let entered = Arc::new(Notify::new());
        let mut desk = Desk {
            stream,
            stall: Some(entered.clone()),
            ..Default::default()
        };
        let stop = Cancellation::new();
        let signal = stop.clone();
        let driver = tokio::spawn(async move {
            let report = run(&mut desk, Limits::default(), signal).await;
            (desk, report)
        });
        // Bound the supervisor, never poll the driver from its timeout.
        let limit = Duration::from_secs(5);
        timeout(limit, entered.notified()).await.unwrap();
        stop.cancel();
        let (desk, report) = timeout(limit, driver).await.unwrap().unwrap();
        assert_eq!(
            report,
            Report {
                turns: 1,
                tools: 0,
                exit: Exit::Failed(Failure::Cancelled)
            }
        );
        assert!(!desk.local.is_cancelled());
        assert!(desk.history.is_empty());
        desk.log.verify(&[
            Bound(1),
            Check,
            Prepared(stream),
            Recorded(1),
            Sent,
            Finished(1),
        ]);
    }
}
