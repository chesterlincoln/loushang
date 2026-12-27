use loushang::ai::*;
use serde_json::Value;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Duration,
};
use tokio::{sync::Notify, time::timeout};

#[derive(Default)]
struct Witness {
    blocked: Notify,
    released: Notify,
    last_sent: AtomicBool,
}

struct Claim(Arc<Witness>);
impl Drop for Claim {
    fn drop(&mut self) {
        self.0.released.notify_one();
    }
}

struct Flood(Arc<Witness>);
#[async_trait::async_trait]
impl Adapter for Flood {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        let _in_use = Claim(self.0.clone());
        for _ in 0..16 {
            out.emit(Part::Text("x".into())).await?;
        }
        let last = out.emit(Part::Text("end".into()));
        tokio::pin!(last);
        tokio::select! {
            biased;
            result = &mut last => return result,
            _ = std::future::ready(()) => self.0.blocked.notify_one(),
        }
        last.await?;
        self.0.last_sent.store(true, SeqCst);
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn cancel_a_blocked_publisher_without_draining_the_queue() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let witness = Arc::new(Witness::default());
    let opts = CallOptions::with_adapter(Flood(witness.clone()));
    let cancel = opts.cancellation.clone();
    let reply = stream(
        catalog.resolve("lab/writer").unwrap(),
        Context::user("生成"),
        opts,
    )
    .await
    .unwrap();
    let view = reply.monitor();
    let limit = Duration::from_secs(2);
    timeout(limit, witness.blocked.notified()).await.unwrap();
    assert!(!view.snapshot().worker_joined);
    cancel.cancel();
    // finish can drain events. The adapter must give up its resource first.
    timeout(limit, witness.released.notified()).await.unwrap();
    assert!(!view.snapshot().worker_joined);
    assert_eq!(
        timeout(limit, reply.finish()).await.unwrap(),
        Err(CallError::Cancelled)
    );
    let end = view.snapshot();
    assert_eq!(end.stage, Stage::Finished(Err(CallError::Cancelled)));
    assert_eq!(end.attempt, 1);
    assert!(end.worker_joined);
    assert!(!witness.last_sent.load(SeqCst));
}
