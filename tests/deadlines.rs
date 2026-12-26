use loushang::ai::*;
use serde_json::Value;
use std::time::Duration;

struct SlowPoll;
#[async_trait::async_trait]
impl Adapter for SlowPoll {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        // Deterministically delay a *single* future poll, as with expensive decoding.
        std::thread::sleep(Duration::from_millis(55));
        out.emit(Part::Text("late".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
async fn run(total: u64, idle: u64) -> Result<Reply, CallError> {
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = c.resolve("lab/writer").unwrap();
    let mut options = CallOptions::with_adapter(SlowPoll);
    options.timeout = Duration::from_millis(total);
    options.idle_timeout = Duration::from_millis(idle);
    complete(model, Context::user("test"), options).await
}
#[tokio::test]
async fn deadline_is_checked_even_if_transport_never_yields() {
    assert_eq!(run(15, 500).await.err(), Some(CallError::Timeout));
}
#[tokio::test]
async fn idle_expiry_precedes_late_progress() {
    assert_eq!(run(500, 15).await.err(), Some(CallError::IdleTimeout));
}

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Clone, Copy)]
enum Mode {
    LateUnavailable,
    AfterEnd,
    CancelLate,
    Ready,
    EmptyThenFail,
    Abandon,
    Empty,
    AfterText,
    AfterUsage,
    Backpressure,
    SlowRecord,
    SlowPrepare,
    Cancel,
}
type Final = (u16, Result<Stop, CallError>, Usage);
struct Probe {
    rejected: Mutex<Option<CallError>>,
    mode: Mode,
    sends: AtomicUsize,
    records: AtomicUsize,
    outcomes: Mutex<Vec<Final>>,
    full: tokio::sync::Notify,
    cancel: Cancellation,
}
fn slow() {
    std::thread::sleep(Duration::from_millis(90));
}
#[async_trait::async_trait]
impl Adapter for Probe {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        if matches!(self.mode, Mode::SlowPrepare) {
            slow();
        }
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, Ordering::Relaxed);
        match self.mode {
            Mode::LateUnavailable => {
                slow();
                return Err(CallError::Unavailable);
            }
            Mode::AfterText | Mode::AfterUsage => {
                out.emit(Part::Text("keep".into())).await?;
                out.emit(Part::Usage(Usage {
                    input: Some(7),
                    ..Default::default()
                }))
                .await?;
                slow();
                let part = if matches!(self.mode, Mode::AfterText) {
                    Part::Text("late".into())
                } else {
                    Part::Usage(Usage {
                        input: Some(100),
                        ..Default::default()
                    })
                };
                // A faulty extension cannot undo a rejected emission.
                let _ = out.emit(part).await;
                return Ok(());
            }
            Mode::AfterEnd => {
                out.emit(Part::Text("keep".into())).await?;
                out.emit(Part::End(Stop::Complete)).await?;
                slow();
                return Ok(());
            }
            Mode::Empty => loop {
                tokio::time::sleep(Duration::from_millis(12)).await;
                out.emit(Part::Text(String::new())).await?;
                out.emit(Part::Usage(Usage::default())).await?;
            },
            Mode::Abandon => {
                for _ in 0..16 {
                    out.emit(Part::Text("a".into())).await?;
                }
                let _ = tokio::time::timeout(
                    Duration::from_millis(20),
                    out.emit(Part::Text("dropped".into())),
                )
                .await;
                self.full.notify_one();
                let _ = out.emit(Part::End(Stop::Complete)).await;
                return Ok(());
            }
            Mode::Backpressure => {
                for _ in 0..16 {
                    out.emit(Part::Text("x".into())).await?;
                }
                self.full.notify_one();
                out.emit(Part::Text("last".into())).await?;
            }
            Mode::Ready => {
                out.emit(Part::Text("ready".into())).await?;
            }
            Mode::CancelLate => {
                slow();
                self.cancel.cancel();
                return Err(CallError::Unavailable);
            }
            Mode::EmptyThenFail => {
                out.emit(Part::Text(String::new())).await?;
                out.emit(Part::Usage(Usage::default())).await?;
                return Err(CallError::Unavailable);
            }
            Mode::Cancel => {
                self.cancel.cancel();
                let result = out.emit(Part::Text("late".into())).await;
                *self.rejected.lock().unwrap() = result.as_ref().err().cloned();
                result?;
            }
            _ => panic!("expired before send"),
        }
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[async_trait::async_trait]
impl Recorder for Probe {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        self.records.fetch_add(1, Ordering::Relaxed);
        if matches!(self.mode, Mode::SlowRecord) {
            slow();
            return Err(CallError::Recording);
        }
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.outcomes
            .lock()
            .unwrap()
            .push((o.attempts, o.result, o.usage.clone()));
    }
}
async fn start(mode: Mode, total: u64, idle: u64) -> (ReplyStream, Arc<Probe>) {
    let p = Arc::new(Probe {
        rejected: Mutex::default(),
        mode,
        sends: AtomicUsize::new(0),
        records: AtomicUsize::new(0),
        outcomes: Mutex::default(),
        full: Default::default(),
        cancel: Cancellation::new(),
    });
    let options = CallOptions {
        adapter: Some(p.clone()),
        recorder: Some(p.clone()),
        cancellation: p.cancel.clone(),
        timeout: Duration::from_millis(total),
        idle_timeout: Duration::from_millis(idle),
        max_attempts: 3,
        ..Default::default()
    };
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let r = stream(
        c.resolve("lab/writer").unwrap(),
        Context::user("test"),
        options,
    )
    .await
    .unwrap();
    (r, p)
}
#[tokio::test]
async fn a_late_failure_cannot_trigger_another_attempt() {
    for (total, idle, error) in [
        (30, 500, CallError::Timeout),
        (500, 30, CallError::IdleTimeout),
        (30, 30, CallError::Timeout),
    ] {
        let (r, p) = start(Mode::LateUnavailable, total, idle).await;
        assert_eq!(r.finish().await, Err(error.clone()));
        assert_eq!(p.sends.load(Ordering::Relaxed), 1);
        assert_eq!(p.records.load(Ordering::Relaxed), 1);
        assert_eq!(
            *p.outcomes.lock().unwrap(),
            vec![(1, Err(error), Usage::default())]
        );
    }
}
#[tokio::test]
async fn the_last_on_time_usage_and_text_survive_but_no_late_part_does() {
    for mode in [Mode::AfterUsage, Mode::AfterText] {
        let (mut r, p) = start(mode, 500, 30).await;
        assert_eq!(r.next().await, Some(Event::Text("keep".into())));
        let u = Usage {
            input: Some(7),
            ..Default::default()
        };
        assert_eq!(r.next().await, Some(Event::Usage(u.clone())));
        assert_eq!(r.next().await, None);
        assert_eq!(r.finish().await, Err(CallError::IdleTimeout));
        assert_eq!(
            *p.outcomes.lock().unwrap(),
            vec![(1, Err(CallError::IdleTimeout), u)]
        );
    }
}
#[tokio::test]
async fn end_is_not_confirmation() {
    let (mut r, p) = start(Mode::AfterEnd, 30, 500).await;
    assert_eq!(r.next().await, Some(Event::Text("keep".into())));
    assert_eq!(r.finish().await, Err(CallError::Timeout));
    assert_eq!(p.sends.load(Ordering::Relaxed), 1);
}
#[tokio::test]
async fn local_preparation_and_recording_consume_only_the_attempt_deadline() {
    for mode in [Mode::SlowPrepare, Mode::SlowRecord] {
        let (r, p) = start(mode, 30, 500).await;
        assert_eq!(r.finish().await, Err(CallError::Timeout));
        assert_eq!(
            p.records.load(Ordering::Relaxed),
            usize::from(matches!(mode, Mode::SlowRecord))
        );
        assert_eq!(p.sends.load(Ordering::Relaxed), 0);
        assert_eq!(p.outcomes.lock().unwrap().len(), 1);
    }
}
#[tokio::test]
async fn consumer_stalls_do_not_look_like_provider_stalls_but_still_cost_total_time() {
    for total in [2000, 70] {
        let (r, p) = start(Mode::Backpressure, total, 30).await;
        tokio::time::timeout(Duration::from_secs(2), p.full.notified())
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(130)).await;
        if total > 130 {
            assert_eq!(r.finish().await.unwrap().text, "xxxxxxxxxxxxxxxxlast");
        } else {
            assert_eq!(r.finish().await, Err(CallError::Timeout));
        }
        assert_eq!(p.sends.load(Ordering::Relaxed), 1);
    }
}
#[tokio::test]
async fn cancellation_reaches_the_producer_in_the_same_poll() {
    let (r, p) = start(Mode::Cancel, 500, 500).await;
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
    assert_eq!(*p.rejected.lock().unwrap(), Some(CallError::Cancelled));
    assert_eq!(p.outcomes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn empty_parts_cannot_extend_an_idle_call() {
    let (r, p) = start(Mode::Empty, 1000, 80).await;
    assert_eq!(r.finish().await, Err(CallError::IdleTimeout));
    assert_eq!(p.sends.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn abandoning_an_inflight_publication_cannot_confirm_an_unseen_answer() {
    let (r, p) = start(Mode::Abandon, 2000, 500).await;
    tokio::time::timeout(Duration::from_secs(3), p.full.notified())
        .await
        .unwrap();
    assert_eq!(r.finish().await, Err(CallError::Protocol));
    assert_eq!(p.outcomes.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn cancellation_dominates_even_when_both_clocks_expire() {
    let (r, p) = start(Mode::CancelLate, 30, 30).await;
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
    assert_eq!(
        *p.outcomes.lock().unwrap(),
        vec![(1, Err(CallError::Cancelled), Usage::default())]
    );
    assert_eq!(p.sends.load(Ordering::Relaxed), 1);
}
#[tokio::test]
async fn cancellation_between_eof_and_confirmation_is_observable() {
    let (mut r, p) = start(Mode::Ready, 1000, 1000).await;
    assert_eq!(r.next().await, Some(Event::Text("ready".into())));
    assert_eq!(r.next().await, None);
    assert!(p.outcomes.lock().unwrap().is_empty());
    p.cancel.cancel();
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
    assert_eq!(
        *p.outcomes.lock().unwrap(),
        vec![(1, Err(CallError::Cancelled), Usage::default())]
    );
}
#[tokio::test]
async fn even_an_empty_block_stops_replay_without_resetting_idle() {
    let (r, p) = start(Mode::EmptyThenFail, 1000, 1000).await;
    assert_eq!(r.finish().await, Err(CallError::Unavailable));
    assert_eq!(p.sends.load(Ordering::Relaxed), 1);
    assert_eq!(
        *p.outcomes.lock().unwrap(),
        vec![(1, Err(CallError::Unavailable), Usage::default())]
    );
}

#[derive(Default)]
struct SlowSecondPreparation {
    prepared: AtomicUsize,
    sent: AtomicUsize,
}
#[async_trait::async_trait]
impl Adapter for SlowSecondPreparation {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        if self.prepared.fetch_add(1, Ordering::Relaxed) > 0 {
            slow();
            return Err(CallError::Unavailable);
        }
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        self.sent.fetch_add(1, Ordering::Relaxed);
        Err(CallError::Unavailable)
    }
}
#[tokio::test]
async fn retry_preparation_cannot_silently_exhaust_the_new_attempt_budget() {
    let service = Arc::new(SlowSecondPreparation::default());
    let options = CallOptions {
        adapter: Some(service.clone()),
        timeout: Duration::from_millis(30),
        max_attempts: 3,
        ..Default::default()
    };
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let m = catalog.resolve("lab/writer").unwrap();
    assert_eq!(
        complete(m, Context::user("check"), options).await,
        Err(CallError::Timeout)
    );
    assert_eq!(service.prepared.load(Ordering::Relaxed), 2);
    assert_eq!(service.sent.load(Ordering::Relaxed), 1);
}
