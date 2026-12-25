//! Observe call boundaries through the public adapter and recording ports.
use loushang::ai::*;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

fn model() -> Model {
    Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone()
}

#[derive(Default)]
struct Audit {
    attempts: Mutex<Vec<(String, u16)>>,
    finished: Mutex<Vec<(String, u16)>>,
}
#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        self.attempts
            .lock()
            .unwrap()
            .push((request.call_id.into(), request.attempt));
        Ok(())
    }
    fn finished(&self, outcome: Outcome<'_>) {
        self.finished
            .lock()
            .unwrap()
            .push((outcome.call_id.into(), outcome.attempts));
    }
}
struct FailOnce {
    sends: AtomicUsize,
    visible: bool,
}
#[async_trait::async_trait]
impl Adapter for FailOnce {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if self.sends.fetch_add(1, Ordering::Relaxed) == 0 {
            if self.visible {
                out.emit(Part::Text("partial".into())).await?;
            }
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn retry_is_scoped_to_one_call_and_stops_at_first_event() {
    let mut ids = vec![];
    for visible in [true, false] {
        let audit = Arc::new(Audit::default());
        let mut opts = CallOptions::with_adapter(FailOnce {
            sends: AtomicUsize::new(0),
            visible,
        });
        opts.max_attempts = 2;
        opts.recorder = Some(audit.clone());
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        opts.trace = Some(tx);
        let mut events = stream(&model(), Context::user("private"), opts)
            .await
            .unwrap();
        if visible {
            assert_eq!(events.next().await, Some(Event::Text("partial".into())));
            assert_eq!(events.finish().await, Err(CallError::Unavailable));
        } else {
            assert_eq!(events.finish().await.unwrap().text, "ok");
        }
        let n = if visible { 1 } else { 2 };
        let attempts = audit.attempts.lock().unwrap();
        let id = attempts[0].0.clone();
        assert!(!id.is_empty() && !ids.contains(&id));
        ids.push(id.clone());
        assert_eq!(
            *attempts,
            (1..=n).map(|i| (id.clone(), i)).collect::<Vec<_>>()
        );
        assert_eq!(*audit.finished.lock().unwrap(), vec![(id, n)]);
        let mut finishes = 0;
        while let Ok(trace) = rx.try_recv() {
            assert!(!format!("{trace:?}").contains("private"));
            if matches!(trace.stage, Stage::Finished(_)) {
                finishes += 1;
            }
        }
        assert_eq!(finishes, 1);
    }
}

struct Stalled {
    flood: bool,
    closed: Arc<tokio::sync::Notify>,
}
struct Signal(Arc<tokio::sync::Notify>);
impl Drop for Signal {
    fn drop(&mut self) {
        self.0.notify_one();
    }
}
#[async_trait::async_trait]
impl Adapter for Stalled {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        let _signal = Signal(self.closed.clone());
        out.emit(Part::Text("begin".into())).await?;
        if self.flood {
            loop {
                out.emit(Part::Text("more".into())).await?;
            }
        }
        std::future::pending().await
    }
}

#[tokio::test]
async fn real_stream_cancel_and_drop_release_backpressured_sender() {
    for drop_only in [false, true] {
        let closed = Arc::new(tokio::sync::Notify::new());
        let opts = CallOptions::with_adapter(Stalled {
            flood: true,
            closed: closed.clone(),
        });
        let cancel = opts.cancellation.clone();
        tokio::time::timeout(Duration::from_secs(2), async {
            let mut events = stream(&model(), Context::user("hi"), opts).await.unwrap();
            assert_eq!(events.next().await, Some(Event::Text("begin".into())));
            tokio::task::yield_now().await;
            if drop_only {
                drop(events);
            } else {
                cancel.cancel();
                closed.notified().await;
                assert_eq!(events.finish().await, Err(CallError::Cancelled));
                return;
            }
            closed.notified().await;
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn idle_and_overall_deadlines_are_distinct() {
    for idle in [true, false] {
        let mut opts = CallOptions::with_adapter(Stalled {
            flood: false,
            closed: Default::default(),
        });
        if idle {
            opts.idle_timeout = Duration::from_millis(20);
        } else {
            opts.timeout = Duration::from_millis(20);
        }
        let actual = complete(&model(), Context::user("hi"), opts).await;
        assert_eq!(
            actual,
            Err(if idle {
                CallError::IdleTimeout
            } else {
                CallError::Timeout
            })
        );
    }
}

struct RecordForever;
#[async_trait::async_trait]
impl Recorder for RecordForever {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        std::future::pending().await
    }
}
#[tokio::test]
async fn recording_counts_toward_the_deadline() {
    let sender = Arc::new(FailOnce {
        sends: AtomicUsize::new(0),
        visible: false,
    });
    let opts = CallOptions {
        recorder: Some(Arc::new(RecordForever)),
        adapter: Some(sender.clone()),
        timeout: Duration::from_millis(30),
        max_attempts: 2,
        ..Default::default()
    };
    let res = tokio::time::timeout(
        Duration::from_secs(2),
        complete(&model(), Context::user("hi"), opts),
    )
    .await
    .unwrap();
    assert_eq!(res, Err(CallError::Timeout));
    assert_eq!(sender.sends.load(Ordering::Relaxed), 0);
}

struct CancelOnCommit(Cancellation);
#[async_trait::async_trait]
impl Recorder for CancelOnCommit {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        self.0.cancel();
        Ok(())
    }
}
#[tokio::test]
async fn cancellation_inside_record_does_not_start_transport() {
    let sender = Arc::new(FailOnce {
        sends: AtomicUsize::new(0),
        visible: false,
    });
    let cancellation = Cancellation::new();
    let opts = CallOptions {
        recorder: Some(Arc::new(CancelOnCommit(cancellation.clone()))),
        adapter: Some(sender.clone()),
        cancellation,
        ..Default::default()
    };
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Cancelled)
    );
    assert_eq!(sender.sends.load(Ordering::Relaxed), 0);
}

struct CancelWhenReady(Cancellation);
#[async_trait::async_trait]
impl Adapter for CancelWhenReady {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        self.0.cancel();
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("cancelled before transmission")
    }
}
#[tokio::test]
async fn cancellation_on_successful_preparation_has_one_outcome() {
    let token = Cancellation::new();
    let audit = Arc::new(Audit::default());
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let opts = CallOptions {
        adapter: Some(Arc::new(CancelWhenReady(token.clone()))),
        recorder: Some(audit.clone()),
        trace: Some(tx),
        cancellation: token,
        ..Default::default()
    };
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Cancelled)
    );
    assert!(audit.attempts.lock().unwrap().is_empty());
    assert_eq!(audit.finished.lock().unwrap().len(), 1);
    assert_eq!(rx.try_recv().unwrap().stage, Stage::Preparing);
    assert_eq!(
        rx.try_recv().unwrap().stage,
        Stage::Finished(Err(CallError::Cancelled))
    );
    assert!(rx.try_recv().is_err());
}
