use loushang::ai::{
    Adapter, CallError, CallOptions, CallSnapshot, Catalog, Context, Event, Output, Part, Request,
    Stage, stream,
};
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

struct Slow(Arc<AtomicBool>);

struct Released(Arc<AtomicBool>);
impl Drop for Released {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}
#[async_trait::async_trait]
impl Adapter for Slow {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok("private-input".into())
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        let _held = Released(self.0.clone());
        out.emit(Part::Text("private-delta".into())).await?;
        std::future::pending().await
    }
}

async fn stop(wait: bool) -> CallSnapshot {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let released = Arc::new(AtomicBool::new(false));
    let options = CallOptions::with_adapter(Slow(released.clone()));
    let cancel = options.cancellation.clone();
    let mut reply = stream(model, Context::user("private-prompt"), options)
        .await
        .unwrap();
    let observer = reply.monitor();
    assert!(matches!(reply.next().await, Some(Event::Text(_))));
    let before = observer.snapshot();
    assert!(!before.worker_joined);
    assert_eq!(before.stage, Stage::Sending);
    cancel.cancel();
    if wait {
        assert_eq!(reply.finish().await.err(), Some(CallError::Cancelled));
    } else {
        drop(reply);
    }
    // 单线程内尚未继续调度，被丢弃的任务仍持有适配器资源。
    assert_eq!(released.load(Ordering::SeqCst), wait);
    let end = observer.snapshot();
    assert_eq!(end.worker_joined, wait);
    assert_eq!(end.stage, Stage::Finished(Err(CallError::Cancelled)));
    assert_eq!(end.call_id, before.call_id);
    assert!(!format!("{end:?}").contains("private"));
    tokio::time::timeout(std::time::Duration::from_secs(2), async {
        while !released.load(Ordering::SeqCst) {
            tokio::task::yield_now().await
        }
    })
    .await
    .unwrap();
    assert_eq!(observer.snapshot(), end);
    end
}

#[tokio::test(flavor = "current_thread")]
async fn confirmation_and_abandonment() {
    let a = stop(true).await;
    let b = stop(false).await;
    assert_ne!(a.call_id, b.call_id);
}

#[tokio::test(flavor = "current_thread")]
async fn abandoning_finish_while_it_waits_is_not_a_join() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let options = CallOptions::with_adapter(Slow(Arc::default()));
    let mut reply = stream(
        catalog.resolve("lab/writer").unwrap(),
        Context::user("x"),
        options,
    )
    .await
    .unwrap();
    let view = reply.monitor();
    assert!(matches!(reply.next().await, Some(Event::Text(_))));
    tokio::select! {
        biased;
        _ = reply.finish() => panic!("expected a pending stream"),
        _ = std::future::ready(()) => {}
    }
    let snapshot = view.snapshot();
    assert_eq!(snapshot.stage, Stage::Finished(Err(CallError::Cancelled)));
    assert!(!snapshot.worker_joined);
}

struct Fault;
#[async_trait::async_trait]
impl Adapter for Fault {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("controlled worker failure");
    }
}

#[derive(Default)]
struct CheckAtNotice {
    view: std::sync::OnceLock<loushang::ai::CallMonitor>,
    seen: AtomicBool,
}
#[async_trait::async_trait]
impl loushang::ai::Recorder for CheckAtNotice {
    async fn record(&self, _: loushang::ai::Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, outcome: loushang::ai::Outcome<'_>) {
        let snapshot = self.view.get().unwrap().snapshot();
        assert_eq!(snapshot.call_id, outcome.call_id);
        assert!(snapshot.worker_joined);
        assert_eq!(snapshot.stage, Stage::Finished(outcome.result));
        assert!(!self.seen.swap(true, Ordering::SeqCst));
    }
}

#[tokio::test(flavor = "current_thread")]
async fn worker_failure_is_joined_before_the_only_terminal_callback() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let audit = Arc::new(CheckAtNotice::default());
    let mut options = CallOptions::with_adapter(Fault);
    options.recorder = Some(audit.clone());
    let reply = stream(
        catalog.resolve("lab/writer").unwrap(),
        Context::user("x"),
        options,
    )
    .await
    .unwrap();
    assert!(audit.view.set(reply.monitor()).is_ok());
    assert_eq!(reply.finish().await.err(), Some(CallError::Protocol));
    assert!(audit.seen.load(Ordering::SeqCst));
}
