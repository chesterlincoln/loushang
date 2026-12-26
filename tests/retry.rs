use loushang::ai::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};

struct Service {
    calls: Arc<Mutex<Vec<String>>>,
    first: CallError,
}
#[async_trait::async_trait]
impl Adapter for Service {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::String(r.model.id().to_string()))
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        let n = {
            let mut c = self.calls.lock().unwrap();
            c.push(v.as_str().unwrap().into());
            c.len()
        };
        if n == 1 {
            return Err(self.first.clone());
        }
        out.emit(Part::Text("confirmed".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[tokio::test]
async fn extensions_can_preserve_uncertainty_without_signaling_a_retry() {
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let m = c.resolve("lab/writer").unwrap();
    for (first, limit, expected) in [
        (CallError::OutcomeUnknown, 3, 1),
        (CallError::Unavailable, 1, 1),
        (CallError::Unavailable, 2, 2),
    ] {
        let calls = Arc::new(Mutex::new(vec![]));
        let mut opts = CallOptions::with_adapter(Service {
            calls: calls.clone(),
            first: first.clone(),
        });
        opts.max_attempts = limit;
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        opts.trace = Some(tx);
        let result = complete(m, Context::user("private-text"), opts).await;
        if expected == 1 {
            assert_eq!(result, Err(first));
        } else {
            assert_eq!(result.unwrap().text, "confirmed");
        }
        assert_eq!(*calls.lock().unwrap(), vec![m.id().to_string(); expected]);
        let mut retries = 0;
        let mut confirmed = vec![];
        while let Some(t) = rx.recv().await {
            assert!(!format!("{t:?}").contains("private-text"));
            match t.stage {
                Stage::Retry => retries += 1,
                Stage::Finished(outcome) => confirmed.push(outcome),
                _ => (),
            }
        }
        assert_eq!(retries, expected - 1);
        assert_eq!(confirmed.len(), 1);
    }
}

#[tokio::test]
async fn cancelling_during_backoff_stops_before_preparing_the_next_attempt() {
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let m = c.resolve("lab/writer").unwrap();
    let calls = Arc::new(Mutex::new(vec![]));
    let mut opts = CallOptions::with_adapter(Service {
        calls: calls.clone(),
        first: CallError::Unavailable,
    });
    opts.max_attempts = 3;
    let cancel = opts.cancellation.clone();
    let (tx, mut rx) = tokio::sync::mpsc::channel(16);
    opts.trace = Some(tx);
    let r = stream(m, Context::user("hi"), opts).await.unwrap();
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        while let Some(t) = rx.recv().await {
            if t.stage == Stage::Retry {
                cancel.cancel();
                return;
            }
        }
        panic!("missing retry notification")
    })
    .await
    .unwrap();
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
    assert_eq!(*calls.lock().unwrap(), vec![m.id().to_string()]);
    let end = rx.recv().await.unwrap();
    assert_eq!(end.attempt, 1);
    assert_eq!(end.stage, Stage::Finished(Err(CallError::Cancelled)));
    assert_eq!(rx.recv().await, None);
}
