use async_trait::async_trait;
use loushang::ai::{
    Adapter, CallError, CallOptions, Catalog, Context, Outcome, Output, Part, Prepared, Recorder,
    Request, Stop, Transport, Usage, complete,
};
use serde_json::Value;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

use CallError::{OutcomeUnknown, Recording, Unavailable, Unsupported};
use Transport::{Conflict, ConnectFailed, HttpStatus, LocalFailure, Response, Unknown};

enum Step {
    FailPreparation,
    Fail(Vec<Transport>, CallError),
    Answer(Vec<Transport>),
    Disconnect(Vec<Transport>),
}
use Step::*;

struct Script {
    steps: Vec<Step>,
    prepared: AtomicUsize,
    sent: AtomicUsize,
}

impl Script {
    fn new(steps: Vec<Step>) -> Arc<Self> {
        Arc::new(Self {
            steps,
            prepared: AtomicUsize::new(0),
            sent: AtomicUsize::new(0),
        })
    }
}

#[async_trait]
impl Adapter for Script {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        let index = self.prepared.fetch_add(1, Relaxed);
        match self.steps[index] {
            FailPreparation => Err(Unsupported),
            _ => Ok(Value::from(index)),
        }
    }

    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        let index = self.sent.fetch_add(1, Relaxed);
        assert_eq!(body, &Value::from(index));
        let step = &self.steps[index];
        let reports = match step {
            FailPreparation => panic!("准备失败后仍发送"),
            Fail(facts, _) | Answer(facts) | Disconnect(facts) => facts,
        };
        for &fact in reports {
            out.report_transport(fact);
        }
        if let Fail(_, error) = step {
            return Err(error.clone());
        }
        out.emit(Part::Text("answer".into())).await?;
        if matches!(step, Disconnect(_)) {
            return Err(OutcomeUnknown);
        }
        out.emit(Part::Usage(Usage {
            output: Some(2),
            ..Default::default()
        }))
        .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

type Receipt = (String, Vec<Transport>, Result<Stop, CallError>);

#[derive(Default)]
struct Audit {
    reject: Option<u16>,
    records: Mutex<Vec<(String, u16)>>,
    receipts: Mutex<Vec<Receipt>>,
}

#[async_trait]
impl Recorder for Audit {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        self.records
            .lock()
            .unwrap()
            .push((request.call_id.to_owned(), request.attempt));
        if self.reject == Some(request.attempt) {
            return Err(Unsupported);
        }
        Ok(())
    }

    fn finished(&self, _: Outcome<'_>) {
        panic!("重写新通知后仍调用了旧钩子")
    }

    fn finished_with_transport(&self, outcome: Outcome<'_>, attempts: &[Transport]) {
        assert_eq!(attempts.len(), usize::from(outcome.attempts));
        assert_eq!(outcome.usage.output, outcome.result.is_ok().then_some(2));
        self.receipts.try_lock().unwrap().push((
            outcome.call_id.to_owned(),
            attempts.to_vec(),
            outcome.result,
        ));
    }
}

async fn call(script: Arc<Script>, recorder: Arc<dyn Recorder>) -> Result<Stop, CallError> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let opts = CallOptions {
        max_attempts: 3,
        adapter: Some(script),
        recorder: Some(recorder),
        ..Default::default()
    };
    let reply = complete(model, Context::user("question"), opts).await?;
    assert_eq!(reply.text, "answer");
    Ok(reply.stop)
}

async fn check(
    steps: Vec<Step>,
    reject: Option<u16>,
    facts: &[Transport],
    result: Result<Stop, CallError>,
) {
    let prepares = steps.len();
    let records = prepares - usize::from(matches!(steps.last(), Some(FailPreparation)));
    let script = Script::new(steps);
    let audit = Arc::new(Audit {
        reject,
        ..Default::default()
    });
    assert_eq!(call(script.clone(), audit.clone()).await, result);
    assert_eq!(script.prepared.load(Relaxed), prepares);
    assert_eq!(
        script.sent.load(Relaxed),
        records - usize::from(reject.is_some())
    );

    let log = audit.records.lock().unwrap();
    let receipts = audit.receipts.lock().unwrap();
    assert_eq!(log.len(), records);
    if facts.is_empty() {
        assert!(receipts.is_empty());
        return;
    }
    let id = &log[0].0;
    assert!(!id.is_empty());
    for (index, (call_id, attempt)) in log.iter().enumerate() {
        assert_eq!(call_id, id);
        assert_eq!(usize::from(*attempt), index + 1);
    }
    assert_eq!(receipts.as_slice(), &[(id.clone(), facts.to_vec(), result)]);
}

#[tokio::test]
async fn same_error_distinct_attempts_then_success() {
    check(
        vec![
            Fail(vec![ConnectFailed], Unavailable),
            Fail(vec![HttpStatus(503)], Unavailable),
            Answer(vec![Response, Response]),
        ],
        None,
        &[ConnectFailed, HttpStatus(503), Response],
        Ok(Stop::Complete),
    )
    .await;
}

#[tokio::test]
async fn conflict_and_silence_stay_with_their_attempts() {
    check(
        vec![
            Fail(vec![LocalFailure, ConnectFailed, LocalFailure], Unavailable),
            Fail(vec![], Unavailable),
            Answer(vec![HttpStatus(200)]),
        ],
        None,
        &[Conflict, Unknown, HttpStatus(200)],
        Ok(Stop::Complete),
    )
    .await;
}

#[tokio::test]
async fn reports_never_replace_the_result_or_authorize_retries() {
    for (reports, expected) in [
        (vec![], Unknown),
        (vec![LocalFailure], LocalFailure),
        (vec![HttpStatus(100)], HttpStatus(100)),
        (vec![HttpStatus(999), HttpStatus(999)], HttpStatus(999)),
        (vec![HttpStatus(0)], Conflict),
        (vec![HttpStatus(99)], Conflict),
        (vec![HttpStatus(1000)], Conflict),
        (vec![HttpStatus(u16::MAX), Response], Conflict),
        (vec![HttpStatus(200), HttpStatus(201)], Conflict),
        (vec![Unknown], Conflict),
        (vec![Conflict, ConnectFailed], Conflict),
        (vec![Response, Unknown, Response], Conflict),
        (vec![HttpStatus(503)], HttpStatus(503)),
    ] {
        check(
            vec![Fail(reports, OutcomeUnknown)],
            None,
            &[expected],
            Err(OutcomeUnknown),
        )
        .await;
    }
}

#[tokio::test]
async fn partial_text_neither_proves_nor_erases_a_response() {
    for (reports, expected) in [(vec![], Unknown), (vec![HttpStatus(200)], HttpStatus(200))] {
        check(
            vec![Disconnect(reports)],
            None,
            &[expected],
            Err(OutcomeUnknown),
        )
        .await;
    }
}

#[tokio::test]
async fn only_started_attempts_get_slots_even_if_send_is_skipped() {
    check(vec![FailPreparation], None, &[], Err(Unsupported)).await;
    check(vec![Answer(vec![])], Some(1), &[Unknown], Err(Recording)).await;
    let first = || Fail(vec![ConnectFailed], Unavailable);
    check(
        vec![first(), FailPreparation],
        None,
        &[ConnectFailed, Unknown],
        Err(Unsupported),
    )
    .await;
    check(
        vec![first(), Answer(vec![])],
        Some(2),
        &[ConnectFailed, Unknown],
        Err(Recording),
    )
    .await;
}

#[derive(Default)]
struct Legacy(AtomicUsize);

#[async_trait]
impl Recorder for Legacy {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }

    fn finished(&self, outcome: Outcome<'_>) {
        assert_eq!(outcome.attempts, 2);
        assert_eq!(outcome.result, Ok(Stop::Complete));
        assert_eq!(outcome.usage.output, Some(2));
        self.0.fetch_add(1, Relaxed);
    }
}

#[tokio::test]
async fn existing_recorder_gets_one_final_notification() {
    let recorder = Arc::new(Legacy::default());
    let script = Script::new(vec![Fail(vec![ConnectFailed], Unavailable), Answer(vec![])]);
    assert_eq!(call(script, recorder.clone()).await, Ok(Stop::Complete));
    assert_eq!(recorder.0.load(Relaxed), 1);
}
