use super::{App, Error, Notes, ai, fixture, session_turn, wait};
use ai::{CallError, Part, Stop};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};
use tokio::sync::Notify;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scenario {
    LoseAfterPrepare,
    LoseAfterRecord,
    LoseBeforeRetry,
    RetryTwice,
    PartialReply,
    PrepareError,
    PendingRecord,
    PendingSend,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Prepare,
    Record(u16),
    Send(u16),
    Finished(u16, Result<Stop, CallError>),
}

#[derive(Default)]
struct History {
    attempt: u16,
    call: Option<String>,
    recorded_body: Option<usize>,
    steps: Vec<Step>,
}

impl History {
    fn start_send(&mut self, body: &Value) -> u16 {
        assert_eq!(body, &json!(self.attempt));
        if let Some(recorded) = self.recorded_body.take() {
            assert_eq!(recorded, std::ptr::from_ref(body).addr());
        }
        self.steps.push(Step::Send(self.attempt));
        self.attempt
    }
}

#[derive(Clone)]
struct Probe {
    scenario: Scenario,
    active: Arc<AtomicBool>,
    history: Arc<Mutex<History>>,
    entered: Arc<Notify>,
    resume: Arc<Notify>,
    finished: Arc<Notify>,
}

impl Probe {
    fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            active: Arc::new(AtomicBool::new(true)),
            history: Default::default(),
            entered: Default::default(),
            resume: Default::default(),
            finished: Default::default(),
        }
    }

    fn open(&self, record: bool) -> (tempfile::TempDir, App) {
        let (dir, first) = fixture();
        drop(first);
        let (log, mut turn) = session_turn(dir.path());
        turn.options = ai::CallOptions::with_adapter(self.clone());
        turn.options.max_attempts = 3;
        if record {
            turn.options.recorder = Some(Arc::new(self.clone()));
        }
        let active = self.active.clone();
        let app = App::open_guarded(log, Notes(None), turn, move || active.load(SeqCst)).unwrap();
        (dir, app)
    }
    async fn await_signal(&self, signal: &Notify) {
        tokio::time::timeout(Duration::from_secs(3), signal.notified())
            .await
            .unwrap()
    }

    fn check(&self, expected: &[Step]) {
        assert_eq!(
            self.history.lock().unwrap().steps,
            expected,
            "{:?}",
            self.scenario
        )
    }
}

#[async_trait::async_trait]
impl ai::Adapter for Probe {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        let mut history = self.history.lock().unwrap();
        history.steps.push(Step::Prepare);
        history.attempt += 1;
        if self.scenario == Scenario::PrepareError {
            return Err(CallError::InvalidInput);
        }
        if self.scenario == Scenario::LoseAfterPrepare {
            self.active.store(false, SeqCst);
        }
        Ok(json!(history.attempt))
    }

    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        let attempt = self.history.lock().unwrap().start_send(body);
        match self.scenario {
            Scenario::RetryTwice if attempt < 3 => {
                self.entered.notify_one();
                return Err(CallError::Unavailable);
            }
            Scenario::LoseBeforeRetry => {
                self.active.store(false, SeqCst);
                return Err(CallError::Unavailable);
            }
            Scenario::PartialReply => {
                out.emit(Part::Text("partial".into())).await?;
                return Err(CallError::Unavailable);
            }
            Scenario::PendingSend => {
                out.emit(Part::Text("uncommitted".into())).await?;
                self.entered.notify_one();
                self.resume.notified().await;
            }
            _ => {}
        }
        out.emit(Part::Text("done".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[async_trait::async_trait]
impl ai::Recorder for Probe {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        panic!("record_attempt override was bypassed")
    }

    async fn record_attempt(
        &self,
        logical: ai::Request<'_>,
        prepared: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        {
            let mut history = self.history.lock().unwrap();
            assert_eq!(logical.model.id(), prepared.model);
            assert_eq!(prepared.attempt, history.attempt);
            assert_eq!(prepared.body, &json!(prepared.attempt));
            let call = history
                .call
                .get_or_insert_with(|| prepared.call_id.to_owned());
            assert_eq!(call, prepared.call_id);
            history.recorded_body = Some(std::ptr::from_ref(prepared.body).addr());
            history.steps.push(Step::Record(prepared.attempt));
        }
        if self.scenario == Scenario::PendingRecord {
            self.entered.notify_one();
            self.resume.notified().await;
        }
        if self.scenario == Scenario::LoseAfterRecord {
            self.active.store(false, SeqCst);
        }
        Ok(())
    }

    fn finished(&self, outcome: ai::Outcome<'_>) {
        let mut history = self.history.lock().unwrap();
        if let Some(call) = &history.call {
            assert_eq!(call, outcome.call_id);
        }
        history
            .steps
            .push(Step::Finished(outcome.attempts, outcome.result));
        self.finished.notify_one();
    }
}

use Scenario::*;
use Step::*;

#[tokio::test]
async fn withdrawal_prevents_the_next_callback_even_without_a_recorder() {
    for (scenario, record, expected) in [
        (
            LoseAfterPrepare,
            true,
            vec![Prepare, Finished(1, Err(CallError::Recording))],
        ),
        (LoseAfterPrepare, false, vec![Prepare]),
        (
            LoseAfterRecord,
            true,
            vec![Prepare, Record(1), Finished(1, Err(CallError::Cancelled))],
        ),
        (
            LoseBeforeRetry,
            true,
            vec![
                Prepare,
                Record(1),
                Send(1),
                Finished(2, Err(CallError::Cancelled)),
            ],
        ),
    ] {
        let probe = Probe::new(scenario);
        let (_dir, host) = probe.open(record);
        let writer = host.take_control().unwrap();
        writer.send("one", "review").unwrap();
        if record {
            probe.await_signal(&probe.finished).await;
        } else {
            tokio::time::timeout(Duration::from_secs(3), async {
                while probe.active.load(SeqCst) {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        }
        assert_eq!(writer.verify_control(), Err(Error::Denied));
        host.shutdown().await.unwrap();
        probe.check(&expected);
    }
}

const RETRIED: &[Step] = &[
    Prepare,
    Record(1),
    Send(1),
    Prepare,
    Record(2),
    Send(2),
    Prepare,
    Record(3),
    Send(3),
    Finished(3, Ok(Stop::Complete)),
];

#[tokio::test]
async fn retry_reuses_the_call_identity_but_prepares_each_body_once() {
    let probe = Probe::new(RetryTwice);
    let (_dir, host) = probe.open(true);
    let writer = host.take_control().unwrap();
    writer.send("one", "review").unwrap();
    wait(&writer, false).await;
    assert_eq!(writer.verify_control(), Ok(()));
    host.shutdown().await.unwrap();
    probe.check(RETRIED);
}

#[tokio::test]
async fn early_rejection_has_no_notification_and_partial_output_cannot_retry() {
    for (scenario, expected) in [
        (PrepareError, vec![Prepare]),
        (
            PartialReply,
            vec![
                Prepare,
                Record(1),
                Send(1),
                Finished(1, Err(CallError::Unavailable)),
            ],
        ),
    ] {
        let probe = Probe::new(scenario);
        let (_dir, host) = probe.open(true);
        let writer = host.take_control().unwrap();
        writer.send("one", "review").unwrap();
        wait(&writer, false).await;
        host.shutdown().await.unwrap();
        probe.check(&expected);
    }
}

#[tokio::test]
async fn takeover_keeps_the_grant_and_cannot_resubmit_the_old_operation() {
    for scenario in [PendingRecord, PendingSend] {
        let probe = Probe::new(scenario);
        let (_dir, host) = probe.open(true);
        let writer = host.take_control().unwrap();
        writer.send("one", "review").unwrap();
        probe.await_signal(&probe.entered).await;
        if scenario == PendingSend {
            tokio::time::timeout(Duration::from_secs(2), async {
                while writer.view(0).unwrap().draft != "uncommitted" {
                    tokio::task::yield_now().await;
                }
            })
            .await
            .unwrap();
        }
        let next = host.take_control().unwrap();
        let view = next.view(0).unwrap();
        assert!(view.draft.is_empty(), "接管后不应继承草稿");
        assert!(
            view.lines
                .iter()
                .any(|line| line.kind == "user" && line.text == "review")
        );
        assert!(view.lines.iter().all(|line| line.text != "uncommitted"));
        assert_eq!(writer.verify_control(), Err(Error::Denied));
        assert_eq!(next.verify_control(), Ok(()));
        probe.resume.notify_one();
        wait(&next, false).await;
        assert_eq!(next.send("one", "review"), Ok(false));
        host.shutdown().await.unwrap();
        let mut expected = vec![Prepare, Record(1)];
        if scenario == PendingSend {
            expected.push(Send(1));
        }
        expected.push(Finished(1, Err(CallError::Cancelled)));
        probe.check(&expected);
    }
}

// Only implement record. The SDK's default record_attempt must still reach it.
struct Journal(Arc<Mutex<Vec<String>>>);

#[async_trait::async_trait]
impl ai::Recorder for Journal {
    async fn record(&self, prepared: ai::Prepared<'_>) -> Result<(), CallError> {
        assert_eq!(prepared.attempt, 1);
        self.0.lock().unwrap().push(prepared.call_id.to_owned());
        Ok(())
    }
}

struct Excerpts(bool);

#[async_trait::async_trait]
impl ai::Adapter for Excerpts {
    fn supports_assistant_text(&self) -> bool {
        self.0
    }

    fn prepare(&self, request: ai::Request<'_>) -> Result<Value, CallError> {
        Ok(json!(request.context.messages.len()))
    }

    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        out.emit(Part::Text(body.to_string())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn a_reopened_session_uses_the_new_transport_capability_and_record_policy() {
    let (dir, first) = fixture();
    drop(first);
    let records = Arc::new(Mutex::new(Vec::new()));
    for (op, supports, result) in [
        ("first", false, Some("1")),
        ("declined", false, None),
        ("allowed", true, Some("3")),
    ] {
        let (session, mut turn) = session_turn(dir.path());
        turn.include_history = true;
        turn.options = ai::CallOptions::with_adapter(Excerpts(supports));
        turn.options.recorder = Some(Arc::new(Journal(records.clone())));
        let app = App::open_guarded(session, Notes(None), turn, || true).unwrap();
        let writer = app.take_control().unwrap();
        let cursor = writer.view(0).unwrap().cursor;
        writer.send(op, "check").unwrap();
        wait(&writer, false).await;
        let view = writer.view(cursor).unwrap();
        let answer = view.lines.iter().find(|line| line.kind == "assistant");
        assert_eq!(answer.map(|line| line.text.as_str()), result);
        let expected = if result.is_some() {
            super::InteractionEnd::Finished
        } else {
            super::InteractionEnd::Incomplete
        };
        assert_eq!(writer.interaction_end(cursor), Ok(expected));
        app.shutdown().await.unwrap();
    }
    let ids = records.lock().unwrap();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
}

#[tokio::test]
async fn timeout_during_recording_preserves_the_attempt_and_never_sends() {
    let (dir, probe, app) = pending_record();
    let writer = app.take_control().unwrap();
    writer.send("once", "check").unwrap();
    probe.await_signal(&probe.entered).await;
    wait(&writer, false).await;
    probe.check(&[Prepare, Record(1), Finished(1, Err(CallError::Timeout))]);
    assert_eq!(writer.send("once", "check"), Ok(false));
    app.shutdown().await.unwrap();
    let _released = session_turn(dir.path());
}

fn pending_record() -> (tempfile::TempDir, Probe, App) {
    let (dir, first) = fixture();
    drop(first);
    let (session, mut turn) = session_turn(dir.path());
    let probe = Probe::new(PendingRecord);
    turn.options = ai::CallOptions::with_adapter(probe.clone());
    turn.options.timeout = Duration::from_millis(250);
    turn.options.recorder = Some(Arc::new(probe.clone()));
    let app = App::open_guarded(session, Notes(None), turn, || true).unwrap();
    (dir, probe, app)
}

// The test and SDK share a single paused runtime. The sender cannot yield
// between notifying us, returning Unavailable and polling the retry timer.
#[tokio::test(start_paused = true)]
async fn revocation_inside_backoff_blocks_the_second_preparation() {
    for revoke in [false, true] {
        let probe = Probe::new(RetryTwice);
        let (dir, host) = probe.open(true);
        let writer = host.take_control().unwrap();
        assert_eq!(writer.send("backoff", "review"), Ok(true));
        probe.await_signal(&probe.entered).await;
        let first = tokio::time::Instant::now();
        tokio::time::advance(Duration::from_millis(25)).await;
        assert_eq!(first.elapsed(), Duration::from_millis(25));
        probe.check(&[Prepare, Record(1), Send(1)]);
        if revoke {
            probe.active.store(false, SeqCst);
        }
        probe.await_signal(&probe.finished).await;
        assert!(first.elapsed() >= Duration::from_millis(50));
        if revoke {
            assert_eq!(writer.verify_control(), Err(Error::Denied));
        } else {
            wait(&writer, false).await;
        }
        host.shutdown().await.unwrap();
        if revoke {
            probe.check(&[
                Prepare,
                Record(1),
                Send(1),
                Finished(2, Err(CallError::Cancelled)),
            ]);
        } else {
            probe.check(RETRIED);
        }
        let _released = session_turn(dir.path());
    }
}

#[tokio::test(start_paused = true)]
async fn cancellation_and_record_deadline_preserve_one_attempt_and_no_send() {
    for cancel_at in [249, 250, 251] {
        let (dir, probe, host) = pending_record();
        let writer = host.take_control().unwrap();
        assert_eq!(writer.send("once", "check"), Ok(true));
        probe.await_signal(&probe.entered).await;
        probe.check(&[Prepare, Record(1)]);
        tokio::time::advance(Duration::from_millis(cancel_at)).await;
        if cancel_at > 250 {
            probe.await_signal(&probe.finished).await;
        }
        writer.cancel().unwrap();
        wait(&writer, false).await;
        assert_eq!(writer.send("once", "check"), Ok(false));
        host.shutdown().await.unwrap();
        let history = probe.history.lock().unwrap();
        let [Prepare, Record(1), Finished(1, Err(result))] = history.steps.as_slice() else {
            panic!("unexpected callbacks {:?}", history.steps)
        };
        match cancel_at {
            249 => assert_eq!(*result, CallError::Cancelled),
            251 => assert_eq!(*result, CallError::Timeout),
            _ => assert!(matches!(result, CallError::Timeout | CallError::Cancelled)),
        }
        let _released = session_turn(dir.path());
    }
}
