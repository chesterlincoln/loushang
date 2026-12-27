//! 验证增加终态回调后，原有只实现 finished 的记录器仍被调用一次。
use loushang::ai::{self, CallError, Outcome, Prepared, Recorder, Transport};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Old(AtomicUsize);

#[async_trait::async_trait]
impl Recorder for Old {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, outcome: Outcome<'_>) {
        assert_eq!(outcome.call_id, "one");
        assert_eq!(outcome.attempts, 1);
        self.0.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn old_recorder_still_observes_a_single_confirmation() {
    let old = Old::default();
    let outcome = Outcome {
        call_id: "one",
        attempts: 1,
        result: Err(CallError::Unavailable),
        usage: &ai::Usage::default(),
    };
    old.finished_with_transport(outcome, &[Transport::Unknown]);
    assert_eq!(old.0.load(Ordering::Relaxed), 1);
}

#[path = "../examples/attempt_guard/permit.rs"]
mod permit;

struct Report(std::sync::mpsc::Sender<Vec<Transport>>);
#[async_trait::async_trait]
impl Recorder for Report {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished_with_transport(&self, o: Outcome<'_>, observed: &[Transport]) {
        assert_eq!(o.result, Ok(ai::Stop::Complete));
        self.0.send(observed.to_vec()).unwrap();
    }
}

struct Offline;
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, _: ai::Request<'_>) -> Result<serde_json::Value, CallError> {
        Ok(serde_json::Value::Null)
    }
    async fn send(&self, _: &serde_json::Value, out: &ai::Output) -> Result<(), CallError> {
        out.report_transport(Transport::Response);
        out.emit(ai::Part::Text("title".into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

#[tokio::test]
async fn revoking_new_borrows_does_not_swallow_the_original_report() {
    let (tx, rx) = std::sync::mpsc::channel();
    let mut options = ai::CallOptions::with_adapter(Offline);
    options.recorder = Some(std::sync::Arc::new(Report(tx)));
    let (options, guard) = permit::protect(options).unwrap();
    let catalog = ai::Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let mut stream = ai::stream(model, ai::Context::user("title"), options)
        .await
        .unwrap();
    while stream.next().await.is_some() {}
    assert_eq!(guard.close(), 0);
    assert!(rx.try_recv().is_err());
    assert_eq!(stream.finish().await.unwrap().text, "title");
    assert_eq!(rx.try_recv().unwrap(), [Transport::Response]);
    assert!(rx.try_recv().is_err());
}
