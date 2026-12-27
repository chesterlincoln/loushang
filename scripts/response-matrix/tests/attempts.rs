//! One logical call per case. Only the independent peer counts actual requests.
use Transport::{HttpStatus, LocalFailure, Unknown};
use loushang::ai::*;
use receive_lab::fixture;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering::SeqCst},
};

#[derive(Debug, PartialEq)]
enum Fact {
    Check(bool),
    Record(String, u16),
    End(String, u16, Result<Stop, CallError>, Vec<Transport>),
}

struct Host {
    revoked: AtomicBool,
    case: &'static str,
    facts: Mutex<Vec<Fact>>,
}

impl Host {
    fn permitted(&self) -> bool {
        let allowed = !self.revoked.load(SeqCst);
        self.facts.lock().unwrap().push(Fact::Check(allowed));
        allowed
    }
}

#[async_trait::async_trait]
impl Recorder for Host {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.facts
            .lock()
            .unwrap()
            .push(Fact::Record(p.call_id.into(), p.attempt));
        match (self.case, p.attempt) {
            ("reject", _) => return Err(CallError::Recording),
            ("revoke", 1) | ("withdraw", 2) => self.revoked.store(true, SeqCst),
            _ => {}
        }
        Ok(())
    }

    fn finished_with_transport(&self, o: Outcome<'_>, facts: &[Transport]) {
        self.facts.lock().unwrap().push(Fact::End(
            o.call_id.into(),
            o.attempts,
            o.result,
            facts.to_vec(),
        ));
    }
}

fn managed(model: &Model, host: Arc<Host>) -> Arc<dyn Adapter> {
    let approved = model.clone();
    let url = format!("{}/chat/completions", model.base_url());
    let http = HttpAdapter::api_key(model, "lab-only").unwrap();
    Arc::new(
        http.with_authorization("local", move |m, to, id| {
            m == &approved && to == url && id == "local" && host.permitted()
        })
        .unwrap(),
    )
}

async fn check(case: &'static str, result: Result<Stop, CallError>, expected: &[Transport]) {
    let (m, ctx, mut options) = fixture(Protocol::OpenAiCompletions, case).unwrap();
    let host = Arc::new(Host {
        revoked: AtomicBool::new(false),
        case,
        facts: Mutex::default(),
    });
    options.adapter = Some(managed(&m, host.clone()));
    options.recorder = Some(host.clone());
    if case == "once" {
        options.max_attempts = 1;
    }
    let cancel = options.cancellation.clone();
    let mut reply = stream(&m, ctx, options).await.unwrap();
    let monitor = reply.monitor();
    let id = monitor.snapshot().call_id;
    if matches!(case, "stopped" | "interrupted") {
        assert_eq!(reply.next().await, Some(Event::Text("首".into())));
    }
    if case == "stopped" {
        // The peer leaves the stream open. Stop reading after the first fragment.
        tokio::task::yield_now().await;
        cancel.cancel();
    }
    let answer = reply.finish().await;
    assert_eq!(
        answer.as_ref().map(|r| r.stop).map_err(Clone::clone),
        result,
        "{case}"
    );
    if let Ok(reply) = answer {
        assert_eq!(reply.text, "已核对");
    }
    let end = monitor.snapshot();
    assert!(end.worker_joined);
    assert_eq!(end.call_id, id);
    assert_eq!(end.stage, Stage::Finished(result.clone()));
    assert_eq!(usize::from(end.attempt), expected.len());
    check_order(&host, id, result, expected);
}

fn check_order(host: &Host, id: String, result: Result<Stop, CallError>, expected: &[Transport]) {
    use Fact::*;
    let mut order = vec![];
    for (attempt, transport) in (1u16..).zip(expected) {
        order.push(Check(true));
        order.push(Record(id.clone(), attempt));
        if host.case != "reject" {
            order.push(Check(*transport != LocalFailure));
        }
    }
    order.push(End(id, expected.len() as u16, result, expected.to_vec()));
    assert_eq!(*host.facts.lock().unwrap(), order, "{}", host.case);
}

#[tokio::test]
async fn reconcile_attempts() {
    use CallError::*;
    check("reject", Err(Recording), &[Unknown]).await;
    check("revoke", Err(Authentication), &[LocalFailure]).await;
    check("once", Err(Unavailable), &[HttpStatus(503)]).await;
    check(
        "withdraw",
        Err(Authentication),
        &[HttpStatus(503), LocalFailure],
    )
    .await;
    check(
        "recover",
        Ok(Stop::Complete),
        &[HttpStatus(503), HttpStatus(200)],
    )
    .await;
    check("interrupted", Err(OutcomeUnknown), &[HttpStatus(200)]).await;
    check("stopped", Err(Cancelled), &[HttpStatus(200)]).await;
}
