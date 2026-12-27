use loushang::ai::{self, CallError, Transport};
use serde_json::Value;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
use tokio::sync::Notify;

type Receipt = (String, Vec<Transport>, Result<ai::Stop, CallError>);
struct Desk(mpsc::Sender<Receipt>);
#[async_trait::async_trait]
impl ai::Recorder for Desk {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished_with_transport(&self, o: ai::Outcome<'_>, observed: &[Transport]) {
        assert_eq!(observed.len(), usize::from(o.attempts));
        self.0
            .send((o.call_id.into(), observed.to_vec(), o.result))
            .unwrap();
    }
}

struct Shared(Arc<Notify>);
struct Late<'a>(&'a ai::Output, &'a Notify);
impl Drop for Late<'_> {
    fn drop(&mut self) {
        self.0.report_transport(Transport::HttpStatus(500));
        self.1.notify_one();
    }
}

#[async_trait::async_trait]
impl ai::Adapter for Shared {
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, CallError> {
        let [ai::Message::User(label)] = r.context.messages.as_slice() else {
            return Err(CallError::InvalidInput);
        };
        Ok(Value::String(label.clone()))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        let _late = Late(out, &self.0);
        if body == "observed" {
            out.report_transport(Transport::HttpStatus(200));
        }
        out.emit(ai::Part::Text("preview".into())).await?;
        std::future::pending().await
    }
}

#[tokio::test]
async fn overlapping_streams_drop_in_reverse_order_and_a_late_observation_cannot_reopen_either() {
    tokio::time::timeout(Duration::from_secs(4), overlap())
        .await
        .unwrap();
}

async fn overlap() {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let (tx, receipts) = mpsc::channel();
    let done = Arc::new(Notify::new());
    let mut options = ai::CallOptions::with_adapter(Shared(done.clone()));
    options.recorder = Some(Arc::new(Desk(tx)));
    let (trace, _ignored) = tokio::sync::mpsc::channel(1);
    options.trace = Some(trace);
    let mut first = ai::stream(&model, ai::Context::user("observed"), options.clone())
        .await
        .unwrap();
    let mut second = ai::stream(&model, ai::Context::user("silent"), options)
        .await
        .unwrap();
    let a = first.monitor();
    let b = second.monitor();
    assert_ne!(a.snapshot().call_id, b.snapshot().call_id);
    for stream in [&mut first, &mut second] {
        assert_eq!(stream.next().await, Some(ai::Event::Text("preview".into())));
    }
    for (stream, monitor, expected) in [
        (second, b, Transport::Unknown),
        (first, a, Transport::HttpStatus(200)),
    ] {
        drop(stream);
        done.notified().await;
        let snapshot = monitor.snapshot();
        assert!(snapshot.dropped_traces > 0);
        assert_eq!(
            receipts.try_recv().unwrap(),
            (snapshot.call_id, vec![expected], Err(CallError::Cancelled))
        );
    }
    assert!(receipts.try_recv().is_err());
}
