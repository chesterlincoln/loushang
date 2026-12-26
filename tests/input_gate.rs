use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn model() -> Model {
    Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone()
}

#[derive(Default)]
struct Log {
    prepared: Vec<Value>,
    records: Vec<(String, u16, Value)>,
    sent: Vec<Value>,
    ends: Vec<(String, u16, Result<Stop, CallError>)>,
}
type Shared = Arc<Mutex<Log>>;

struct Transport(Shared);
#[async_trait::async_trait]
impl Adapter for Transport {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let mut log = self.0.lock().unwrap();
        let body = json!({"sequence":log.prepared.len()+1,"route":r.model.base_url(),"max":r.generation.max_output_tokens,"stream":r.streaming,"schema":r.schema,"count":r.context.messages.len()});
        log.prepared.push(body.clone());
        Ok(body)
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        {
            let mut log = self.0.lock().unwrap();
            assert_eq!(log.records.last().unwrap().2, *body);
            log.sent.push(body.clone());
        }
        if body["sequence"] == 1 && body["stream"] == true {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text(r#"{"count":2}"#.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
enum Policy {
    Allow,
    Reject(u16),
    Cancel(Cancellation),
}
struct Gate(Shared, Policy);
#[async_trait::async_trait]
impl Recorder for Gate {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        panic!("unexpected legacy dispatch")
    }
    async fn record_attempt(&self, r: Request<'_>, p: Prepared<'_>) -> Result<(), CallError> {
        assert!(r.model == &model());
        assert_eq!(r.model.id(), p.model);
        assert_eq!(r.generation.max_output_tokens, Some(128));
        assert_eq!(r.context.messages, [Message::User("count".into())]);
        assert_eq!(p.body["route"], r.model.base_url());
        assert_eq!(p.body["stream"], r.streaming);
        assert_eq!(p.body["max"], 128);
        assert_eq!(p.body["schema"], json!(r.schema));
        assert_eq!(p.body["count"], 1);
        let mut log = self.0.lock().unwrap();
        assert_eq!(log.prepared.last(), Some(p.body));
        assert_eq!(log.sent.len(), log.records.len());
        log.records
            .push((p.call_id.to_owned(), p.attempt, p.body.clone()));
        match &self.1 {
            Policy::Reject(n) if *n == p.attempt => return Err(CallError::Unavailable),
            Policy::Cancel(c) => c.cancel(),
            _ => (),
        }
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.0
            .lock()
            .unwrap()
            .ends
            .push((o.call_id.to_owned(), o.attempts, o.result));
    }
}
fn setup(policy: Policy) -> (CallOptions, Shared) {
    let log = Shared::default();
    let mut o = CallOptions::with_adapter(Transport(log.clone()));
    o.max_attempts = 2;
    o.generation.max_output_tokens = Some(128);
    o.recorder = Some(Arc::new(Gate(log.clone(), policy)));
    (o, log)
}
#[tokio::test]
async fn prepared_after_repair_and_distinct_logical_calls() {
    let (mut o, log) = setup(Policy::Allow);
    let mut c = Context::user("count");
    c.messages.insert(
        0,
        Message::Tool {
            id: "stale".into(),
            content: "unapproved".into(),
            failed: false,
        },
    );
    assert_eq!(
        complete(&model(), c.clone(), o.clone()).await.unwrap_err(),
        CallError::InvalidInput
    );
    assert!(log.lock().unwrap().ends.is_empty());
    o.pairing = Pairing::DropUnpaired;
    assert_eq!(complete(&model(), c, o.clone()).await.unwrap().repairs, 1);
    complete(&model(), Context::user("count"), o).await.unwrap();
    let log = log.lock().unwrap();
    assert_eq!(log.sent, log.prepared);
    assert_eq!(
        (log.ends.len(), log.sent.len(), log.records.len()),
        (2, 2, 2)
    );
    assert_ne!(log.records[0].0, log.records[1].0);
    for ((id, n, b), end) in log.records.iter().zip(&log.ends) {
        assert_eq!(*n, 1);
        assert_eq!(b["stream"], false);
        assert_eq!(end, &(id.clone(), 1, Ok(Stop::Complete)));
    }
}
#[tokio::test]
async fn structured_request_is_not_an_ordinary_completion() {
    let (o, log) = setup(Policy::Allow);
    let schema =
        json!({"type":"object","properties":{"count":{"type":"integer"}},"required":["count"]});
    let reply = complete_structured(&model(), Context::user("count"), schema.clone(), o)
        .await
        .unwrap();
    assert_eq!(reply.value["count"], 2);
    let log = log.lock().unwrap();
    assert_eq!(log.records[0].2["schema"], schema);
    assert_eq!(log.sent.len(), 1);
    assert_eq!(log.ends.len(), 1);
}
#[tokio::test]
async fn retry_freezes_new_body_under_one_id_and_one_outcome() {
    for reject in [false, true] {
        let (o, log) = setup(if reject {
            Policy::Reject(2)
        } else {
            Policy::Allow
        });
        let result = stream(&model(), Context::user("count"), o)
            .await
            .unwrap()
            .finish()
            .await
            .map(|r| r.stop);
        let expected = if reject {
            Err(CallError::Recording)
        } else {
            Ok(Stop::Complete)
        };
        assert_eq!(result, expected);
        let log = log.lock().unwrap();
        assert_eq!(log.records.len(), 2);
        let id = &log.records[0].0;
        assert!(!id.is_empty());
        assert_eq!(log.records[1].0, *id);
        assert_eq!((log.records[0].1, log.records[1].1), (1, 2));
        assert_ne!(log.records[0].2, log.records[1].2);
        assert_eq!(log.sent, log.prepared[..if reject { 1 } else { 2 }]);
        assert_eq!(log.ends, [(id.clone(), 2, expected)]);
    }
}
#[tokio::test]
async fn cancellation_between_commit_and_send() {
    let c = Cancellation::new();
    let (mut o, log) = setup(Policy::Cancel(c.clone()));
    o.cancellation = c;
    assert_eq!(
        complete(&model(), Context::user("count"), o)
            .await
            .unwrap_err(),
        CallError::Cancelled
    );
    let log = log.lock().unwrap();
    assert_eq!(log.records.len(), 1);
    assert!(log.sent.is_empty());
    assert_eq!(
        log.ends,
        [(log.records[0].0.clone(), 1, Err(CallError::Cancelled))]
    );
}
struct Old(Shared);
#[async_trait::async_trait]
impl Recorder for Old {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.0
            .lock()
            .unwrap()
            .records
            .push((p.call_id.to_owned(), p.attempt, p.body.clone()));
        Err(CallError::Unavailable)
    }
}
#[tokio::test]
async fn legacy_veto_is_mandatory() {
    let (mut o, log) = setup(Policy::Allow);
    o.recorder = Some(Arc::new(Old(log.clone())));
    assert_eq!(
        complete(&model(), Context::user("count"), o)
            .await
            .unwrap_err(),
        CallError::Recording
    );
    let log = log.lock().unwrap();
    assert_eq!(log.records.len(), 1);
    assert!(log.sent.is_empty());
}

struct Waiting(tokio::sync::Notify, Shared);
#[async_trait::async_trait]
impl Recorder for Waiting {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(&self, _: Request<'_>, _: Prepared<'_>) -> Result<(), CallError> {
        self.0.notify_one();
        std::future::pending().await
    }
    fn finished(&self, o: Outcome<'_>) {
        self.1
            .lock()
            .unwrap()
            .ends
            .push((o.call_id.into(), o.attempts, o.result));
    }
}
#[tokio::test]
async fn pending_decision_cannot_send_after_timeout_or_cancellation() {
    use std::time::Duration;
    use tokio::time::timeout;
    for cancel in [true, false] {
        let (mut opts, log) = setup(Policy::Allow);
        let waiting = Arc::new(Waiting(tokio::sync::Notify::new(), log.clone()));
        opts.recorder = Some(waiting.clone());
        opts.timeout = if cancel {
            Duration::from_secs(20)
        } else {
            Duration::from_millis(500)
        };
        let token = opts.cancellation.clone();
        let stream = stream(&model(), Context::user("count"), opts)
            .await
            .unwrap();
        timeout(Duration::from_secs(3), waiting.0.notified())
            .await
            .unwrap();
        let err = if cancel {
            token.cancel();
            CallError::Cancelled
        } else {
            CallError::Timeout
        };
        assert_eq!(
            timeout(Duration::from_secs(3), stream.finish())
                .await
                .unwrap(),
            Err(err.clone())
        );
        let log = log.lock().unwrap();
        assert_eq!(log.prepared.len(), 1);
        assert!(log.sent.is_empty());
        assert_eq!(log.ends.len(), 1);
        assert_eq!(log.ends[0].2, Err(err));
    }
}
struct Forward(Shared);
#[async_trait::async_trait]
impl Recorder for Forward {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.0
            .lock()
            .unwrap()
            .records
            .push((p.call_id.to_owned(), p.attempt, p.body.clone()));
        Ok(())
    }
}
#[tokio::test]
async fn legacy_approval_receives_each_retried_payload_once() {
    let (mut opts, log) = setup(Policy::Allow);
    opts.recorder = Some(Arc::new(Forward(log.clone())));
    stream(&model(), Context::user("count"), opts)
        .await
        .unwrap()
        .finish()
        .await
        .unwrap();
    let log = log.lock().unwrap();
    assert_eq!(log.records.len(), 2);
    assert_eq!(log.sent.len(), 2);
    for (i, (_, n, b)) in log.records.iter().enumerate() {
        assert_eq!(*n as usize, i + 1);
        assert_eq!(b, &log.sent[i]);
    }
}
