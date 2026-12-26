use loushang::ai::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;

struct Blocked(Arc<Notify>);
fn accepted() -> Usage {
    Usage {
        input: Some(100),
        ..Usage::default()
    }
}
#[async_trait::async_trait]
impl Adapter for Blocked {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Usage(accepted())).await?;
        // Fill the remaining 15 slots without draining the receiver.
        for _ in 0..15 {
            out.emit(Part::Text("x".into())).await?;
        }
        let second = out.emit(Part::Usage(Usage {
            input: Some(60),
            cache_read: Some(40),
            ..Usage::default()
        }));
        tokio::pin!(second);
        tokio::select! {biased;
            _=&mut second=>panic!("second usage must be pending"),
            _=std::future::ready(())=>{}
        }
        self.0.notify_one();
        second.await
    }
}

#[derive(Default)]
struct Audit(Mutex<Vec<(Result<Stop, CallError>, Usage)>>);
#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, result: Outcome<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((result.result, result.usage.clone()));
    }
}
#[tokio::test]
async fn cancellation_while_usage_waits_for_capacity_preserves_last_publication() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let ready = Arc::new(Notify::new());
    let log = Arc::new(Audit::default());
    let mut opts = CallOptions::with_adapter(Blocked(ready.clone()));
    opts.recorder = Some(log.clone());
    let cancel = opts.cancellation.clone();
    let r = stream(model, Context::user("observe"), opts).await.unwrap();
    let monitor = r.monitor();
    tokio::time::timeout(Duration::from_secs(3), ready.notified())
        .await
        .unwrap();
    assert_eq!(monitor.snapshot().usage, accepted());
    cancel.cancel();
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
    assert_eq!(monitor.snapshot().usage, accepted());
    assert_eq!(
        *log.0.lock().unwrap(),
        vec![(Err(CallError::Cancelled), accepted())]
    );
}
