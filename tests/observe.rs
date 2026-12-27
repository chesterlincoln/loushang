use loushang::ai::*;
use serde_json::Value;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

type Final = (String, u16, Result<Stop, CallError>, Usage);
#[derive(Default)]
struct Local {
    sends: AtomicUsize,
    failures: usize,
    deny: bool,
    disconnect: bool,
    finished: Mutex<Vec<Final>>,
}
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok("private-request".into())
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if self.sends.fetch_add(1, Ordering::Relaxed) < self.failures {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("secret-answer".into())).await?;
        out.emit(Part::Usage(Usage {
            input: Some(12),
            ..Default::default()
        }))
        .await?;
        if self.disconnect {
            return Err(CallError::OutcomeUnknown);
        }
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[async_trait::async_trait]
impl Recorder for Local {
    async fn record(&self, r: Prepared<'_>) -> Result<(), CallError> {
        assert_eq!(r.body, "private-request");
        if self.deny {
            return Err(CallError::Recording);
        }
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.finished.lock().unwrap().push((
            o.call_id.to_string(),
            o.attempts,
            o.result,
            o.usage.clone(),
        ));
    }
}
async fn open(p: &Arc<Local>, trace: Option<tokio::sync::mpsc::Sender<Trace>>) -> ReplyStream {
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let m = c.resolve("lab/writer").unwrap();
    let opts = CallOptions {
        max_attempts: 3,
        adapter: Some(p.clone()),
        recorder: Some(p.clone()),
        trace,
        ..Default::default()
    };
    stream(m, Context::user("private-prompt"), opts)
        .await
        .unwrap()
}
fn terminal(p: &Local, m: &CallMonitor, result: Result<Stop, CallError>, attempt: u16, drops: u32) {
    let s = m.snapshot();
    assert_eq!(s.stage, Stage::Finished(result.clone()));
    assert_eq!(s.attempt, attempt);
    assert_eq!(s.max_attempts, 3);
    assert_eq!(s.dropped_traces, drops);
    assert_eq!(s.retry(), None);
    assert_eq!(
        *p.finished.lock().unwrap(),
        vec![(s.call_id.clone(), attempt, result, s.usage.clone())]
    );
    for secret in [
        "secret-answer",
        "private-request",
        "private-prompt",
        "lab",
        "writer",
        "example.org",
    ] {
        assert!(!format!("{s:?}").contains(secret));
    }
}
#[tokio::test]
async fn a_full_trace_queue_does_not_hide_confirmation_or_expose_the_request() {
    let (tx, mut rx) = tokio::sync::mpsc::channel(1);
    let p = Arc::new(Local::default());
    let weak = Arc::downgrade(&p);
    let mut r = open(&p, Some(tx)).await;
    let m = r.monitor();
    let viewer = r.monitor();
    let other = std::thread::spawn(move || viewer.snapshot());
    assert_eq!(r.next().await, Some(Event::Text("secret-answer".into())));
    while r.next().await.is_some() {}
    assert_eq!(m.snapshot().stage, Stage::Sending);
    assert_eq!(m.snapshot().usage.input, Some(12));
    let mut copy = other.join().unwrap();
    assert_eq!(copy.call_id, m.snapshot().call_id);
    copy.call_id.clear();
    assert_eq!(r.finish().await.unwrap().text, "secret-answer");
    terminal(&p, &m, Ok(Stop::Complete), 1, 2);
    assert!(m.snapshot().worker_joined);
    assert_eq!(rx.recv().await.unwrap().call_id, m.snapshot().call_id);
    assert_eq!(rx.recv().await, None);
    drop(p);
    assert!(weak.upgrade().is_none());
    assert_eq!(m.snapshot().usage.input, Some(12));
}
#[tokio::test]
async fn inspect_backoff_without_issuing_a_retry() {
    for abandon in [false, true] {
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        let p = Arc::new(Local {
            failures: 1,
            ..Default::default()
        });
        let r = open(&p, Some(tx)).await;
        let m = r.monitor();
        loop {
            let t = rx.recv().await.unwrap();
            if t.stage == Stage::Retry {
                assert_eq!(t.attempt, 1);
                break;
            }
        }
        let snap = m.snapshot();
        let plan = snap.retry().unwrap();
        assert_eq!(snap.attempt, 1);
        assert_eq!(plan.next_attempt, 2);
        assert_eq!(plan.delay, Duration::from_millis(50));
        assert_eq!(plan.reason, CallError::Unavailable);
        if abandon {
            drop(r);
            terminal(&p, &m, Err(CallError::Cancelled), 1, 0);
            let frozen = m.snapshot();
            while rx.recv().await.is_some() {}
            assert_eq!(m.snapshot(), frozen);
            assert_eq!(p.sends.load(Ordering::Relaxed), 1);
        } else {
            r.finish().await.unwrap();
            terminal(&p, &m, Ok(Stop::Complete), 2, 0);
        }
    }
}
#[tokio::test]
async fn closed_tracing_and_absent_tracing_are_distinct() {
    for closed in [true, false] {
        let (tx, rx) = tokio::sync::mpsc::channel(1);
        drop(rx);
        let p = Arc::new(Local {
            deny: true,
            ..Default::default()
        });
        let r = open(&p, closed.then_some(tx)).await;
        let m = r.monitor();
        assert_eq!(r.finish().await, Err(CallError::Recording));
        assert_eq!(p.sends.load(Ordering::Relaxed), 0);
        terminal(
            &p,
            &m,
            Err(CallError::Recording),
            1,
            if closed { 2 } else { 0 },
        );
    }
}

#[tokio::test]
async fn observation_is_per_call_and_abandonment_keeps_only_known_usage() {
    let a = Arc::new(Local::default());
    let b = Arc::new(Local::default());
    let mut first = open(&a, None).await;
    let second = open(&b, None).await;
    let view = first.monitor();
    let other = second.monitor();
    assert_ne!(view.snapshot().call_id, other.snapshot().call_id);
    while first.next().await.is_some() {}
    drop(first);
    let before = view.snapshot();
    assert!(!before.worker_joined);
    assert_eq!(before.usage.input, Some(12));
    second.finish().await.unwrap();
    assert_eq!(before, view.snapshot());
    terminal(&a, &view, Err(CallError::Cancelled), 1, 0);
    terminal(&b, &other, Ok(Stop::Complete), 1, 0);
}

#[tokio::test]
async fn dropping_a_viewer_does_not_change_a_lost_receipt() {
    let p = Arc::new(Local {
        disconnect: true,
        ..Default::default()
    });
    let mut r = open(&p, None).await;
    let view = r.monitor();
    drop(r.monitor());
    while r.next().await.is_some() {}
    assert_eq!(r.finish().await, Err(CallError::OutcomeUnknown));
    terminal(&p, &view, Err(CallError::OutcomeUnknown), 1, 0);
    assert!(view.snapshot().worker_joined);
    assert_eq!(view.snapshot().usage.input, Some(12));
}

#[tokio::test]
async fn cancel_during_backoff_never_counts_a_planned_attempt() {
    let p = Arc::new(Local {
        failures: 1,
        ..Default::default()
    });
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::channel(12);
    let options = CallOptions {
        max_attempts: 3,
        trace: Some(tx),
        adapter: Some(p.clone()),
        recorder: Some(p.clone()),
        ..Default::default()
    };
    let cancel = options.cancellation.clone();
    let r = stream(
        c.resolve("lab/writer").unwrap(),
        Context::user("hi"),
        options,
    )
    .await
    .unwrap();
    let m = r.monitor();
    tokio::time::timeout(Duration::from_secs(3), async {
        while let Some(ev) = rx.recv().await {
            if ev.stage == Stage::Retry {
                cancel.cancel();
                return;
            }
        }
        panic!("missing retry");
    })
    .await
    .unwrap();
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
    terminal(&p, &m, Err(CallError::Cancelled), 1, 0);
    assert_eq!(p.sends.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn waiting_after_production_does_not_expire_a_confirmed_result() {
    let p = Arc::new(Local::default());
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let opts = CallOptions {
        max_attempts: 3,
        adapter: Some(p.clone()),
        recorder: Some(p.clone()),
        timeout: Duration::from_millis(120),
        ..Default::default()
    };
    let mut r = stream(c.resolve("lab/writer").unwrap(), Context::user("hi"), opts)
        .await
        .unwrap();
    let m = r.monitor();
    while r.next().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(160)).await;
    assert_eq!(m.snapshot().stage, Stage::Sending);
    r.finish().await.unwrap();
    terminal(&p, &m, Ok(Stop::Complete), 1, 0);
}
