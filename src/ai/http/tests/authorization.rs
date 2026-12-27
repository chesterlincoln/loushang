//! Reuse the AI test listener. No product endpoint can receive a test request.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};
use tokio::net::TcpListener;

#[derive(Default)]
struct Audit {
    revoke: Option<Arc<AtomicBool>>,
    facts: Mutex<Vec<Transport>>,
}

#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        assert!(!p.body.to_string().contains("private-"));
        if let Some(revoke) = &self.revoke {
            revoke.store(true, SeqCst);
        }
        Ok(())
    }
    fn finished_with_transport(&self, _: Outcome<'_>, attempts: &[Transport]) {
        *self.facts.lock().unwrap() = attempts.to_vec();
    }
}

fn address(peer: &TcpListener) -> String {
    format!("http://{}/chat/completions", peer.local_addr().unwrap())
}

fn local(model: &Model, key: &str, url: &str) -> HttpAdapter {
    let mut adapter = HttpAdapter::api_key(model, key).unwrap();
    adapter.endpoint = url.to_owned();
    adapter
}

#[tokio::test]
async fn revocation_at_record_commit_stops_the_first_send() {
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = address(&target);
    let m = model(Chat);
    let revoked = Arc::new(AtomicBool::new(false));
    let host = Arc::new(Audit {
        revoke: Some(revoked.clone()),
        ..Audit::default()
    });
    let bound = local(&m, "private-key", &url);
    let executions = bound.probe.executions.clone();
    let is_revoked = revoked.clone();
    let bound = bound
        .with_authorization("private-user", move |_, actual, account| {
            !is_revoked.load(SeqCst) && actual == url && account == "private-user"
        })
        .unwrap();
    let mut opts = CallOptions::with_adapter(bound);
    opts.recorder = Some(host.clone());
    opts.max_attempts = 2;
    let (trace, mut events) = tokio::sync::mpsc::channel(16);
    opts.trace = Some(trace);
    assert_no_send(&m, opts, &target, CallError::Authentication).await;
    assert!(revoked.load(SeqCst));
    assert_eq!(executions.load(SeqCst), 0);
    assert_eq!(*host.facts.lock().unwrap(), [Transport::LocalFailure]);
    let mut stages = vec![];
    while let Ok(event) = events.try_recv() {
        assert!(!format!("{event:?}").contains("private-"));
        stages.push(event.stage);
    }
    assert_eq!(
        stages,
        [
            Stage::Preparing,
            Stage::Sending,
            Stage::Finished(Err(CallError::Authentication))
        ]
    );
}

#[tokio::test]
async fn only_the_new_grant_can_reach_the_replacement() {
    let m = model(Chat);
    let original = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let replacement = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let first = address(&original);
    let next = address(&replacement);
    let host = Arc::new(());
    let bind = |endpoint: &str, approved: String, key: &str, grant: &Arc<()>| {
        let active = Arc::downgrade(grant);
        let selected = m.clone();
        let checked = local(&m, key, endpoint)
            .with_authorization("blue", move |model, url, account| {
                active.upgrade().is_some()
                    && model == &selected
                    && url == approved
                    && account == "blue"
            })
            .unwrap();
        CallOptions::with_adapter(checked)
    };
    let mut opts = bind(&first, first.clone(), "private-old", &host);
    opts.max_attempts = 2;
    let mut stale = opts.clone();
    let refused = Arc::new(Captured::default());
    stale.recorder = Some(refused.clone());
    let mut moved = bind(&next, first.clone(), "private-old", &host);
    moved.recorder = Some(refused.clone());
    let call = |opts| complete(&m, Context::user("check"), opts);
    let trial = async {
        assert_eq!(call(moved).await, Err(CallError::Authentication));
        let (result, (headers, _)) = tokio::join!(call(opts), async {
            let received = peer::serve(&original, "503 Unavailable", "").await;
            drop(host);
            received
        });
        assert!(header_values(&headers, "authorization") == ["Bearer private-old"]);
        assert_eq!(result, Err(CallError::Authentication));
        let new_grant = Arc::new(());
        let fresh = bind(&next, next.clone(), "private-new", &new_grant);
        assert_eq!(call(stale).await, Err(CallError::Authentication));
        assert!(refused.0.lock().unwrap().is_none());
        let answer = r#"{"choices":[{"message":{"content":"ok"},"finish_reason":"stop"}]}"#;
        let (result, (headers, _)) =
            tokio::join!(call(fresh), peer::serve(&replacement, "200 OK", answer));
        assert_eq!(result.unwrap().text, "ok");
        assert!(headers.starts_with("POST /chat/completions "));
        assert!(header_values(&headers, "authorization") == ["Bearer private-new"]);
        assert!(header_values(&headers, "chatgpt-account-id").is_empty());
        assert_idle(&original).await;
        assert_idle(&replacement).await;
    };
    tokio::time::timeout(Duration::from_secs(8), trial)
        .await
        .unwrap();
}

#[tokio::test]
async fn expired_at_the_boundary_never_reaches_the_recorder_or_peer() {
    use std::sync::atomic::AtomicU64;
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = address(&target);
    let m = model(Chat);
    let clock = Arc::new(AtomicU64::new(9));
    let now = clock.clone();
    let adapter = local(&m, "private-expired", &url);
    let executions = adapter.probe.executions.clone();
    let adapter = adapter
        .with_authorization("blue", move |_, actual, account| {
            actual == url && account == "blue" && now.load(SeqCst) < 10
        })
        .unwrap();
    let record = Arc::new(Captured::default());
    let mut opts = CallOptions::with_adapter(adapter);
    opts.recorder = Some(record.clone());
    clock.store(10, SeqCst);
    assert_no_send(&m, opts, &target, CallError::Authentication).await;
    assert!(record.0.lock().unwrap().is_none());
    assert_eq!(Arc::strong_count(&clock), 1);
    assert_eq!(executions.load(SeqCst), 0);
}

async fn assert_no_send(model: &Model, opts: CallOptions, target: &TcpListener, error: CallError) {
    tokio::select! {
        result = complete(model, Context::user("check"), opts) => assert_eq!(result, Err(error)),
        _ = target.accept() => panic!("connection without permission"),
        _ = tokio::time::sleep(peer::WAIT) => panic!("missing terminal result"),
    }
    assert_idle(target).await;
}

async fn assert_idle(target: &TcpListener) {
    assert!(
        tokio::time::timeout(Duration::from_millis(50), target.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_different_path_after_build_never_reaches_execute() {
    assert_drift_rejected(|request| request.url_mut().set_path("/elsewhere")).await;
}

#[tokio::test]
async fn an_unexpected_account_header_is_rejected_after_build() {
    assert_drift_rejected(|request| {
        request
            .headers_mut()
            .append("chatgpt-account-id", HeaderValue::from_static("other"));
    })
    .await;
}

async fn assert_drift_rejected(alter: fn(&mut reqwest::Request)) {
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = address(&target);
    let m = model(Chat);
    let mut adapter = local(&m, "private-value", &url);
    adapter.probe.alter = Some(alter);
    let executions = adapter.probe.executions.clone();
    // An affirmative host decision cannot override a binding mismatch.
    let checked = adapter.with_authorization("blue", |_, _, _| true).unwrap();
    let audit = Arc::new(Audit::default());
    let mut opts = CallOptions::with_adapter(checked);
    opts.recorder = Some(audit.clone());
    assert_no_send(&m, opts, &target, CallError::Authentication).await;
    assert_eq!(executions.load(SeqCst), 0);
    assert_eq!(*audit.facts.lock().unwrap(), [Transport::LocalFailure]);
}

struct Reject;
#[async_trait::async_trait]
impl Recorder for Reject {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
}

#[tokio::test]
async fn cancellation_and_recording_refusal_stop_before_submission() {
    use std::sync::atomic::AtomicUsize;
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = address(&target);
    let m = model(Chat);
    let checks = Arc::new(AtomicUsize::new(0));
    let seen = checks.clone();
    let adapter = local(&m, "private-key", &url);
    let executions = adapter.probe.executions.clone();
    let bound = adapter
        .with_authorization("blue", move |_, _, _| {
            seen.fetch_add(1, SeqCst);
            true
        })
        .unwrap();
    let mut opts = CallOptions::with_adapter(bound);
    opts.recorder = Some(Arc::new(Reject));
    let mut cancelled = opts.clone();
    cancelled.cancellation = Cancellation::new();
    cancelled.cancellation.cancel();
    assert_no_send(&m, cancelled, &target, CallError::Cancelled).await;
    assert_eq!(checks.load(SeqCst), 0);
    assert_no_send(&m, opts, &target, CallError::Recording).await;
    assert_eq!(checks.load(SeqCst), 1);
    assert_eq!(executions.load(SeqCst), 0);
}

#[tokio::test]
async fn authorized_routes_keep_their_protocol_headers_private() {
    for api in [Chat, Responses, Anthropic] {
        let m = authorized_model(api);
        let (local, reply) = server(&m, "200 OK", tool_result(api, true));
        let mut adapter = if api == Responses {
            HttpAdapter::bearer_with_account(&m, "private-key", "private-blue").unwrap()
        } else {
            HttpAdapter::api_key(&m, "private-key").unwrap()
        };
        let executions = adapter.probe.executions.clone();
        let approved = local.endpoint;
        adapter.endpoint = approved.clone();
        let checked = adapter
            .with_request_id("private-request")
            .unwrap()
            .with_authorization("private-blue", move |model, url, id| {
                model.protocol() == api && url == approved && id == "private-blue"
            })
            .unwrap();
        let record = Arc::new(Captured::default());
        let mut opts = CallOptions::with_adapter(checked);
        opts.recorder = Some(record.clone());
        let mut ctx = Context::user("inspect");
        ctx.tools.push(Tool {
            name: "read".into(),
            description: "inspect".into(),
            parameters: json!({"type":"object"}),
        });
        let pending = stream(&m, ctx, opts).await.unwrap();
        let monitor = pending.monitor();
        assert_eq!(pending.finish().await.unwrap().stop, Stop::ToolUse);
        let (headers, body) = reply.join().unwrap();
        assert_eq!(executions.load(SeqCst), 1);
        check_private_headers(api, &headers);
        let prepared = record.0.lock().unwrap().take().unwrap();
        assert_eq!(body, serde_json::to_vec(&prepared["body"]).unwrap());
        assert!(!format!("{prepared} {:?}", monitor.snapshot()).contains("private-"));
    }
}

fn authorized_model(api: Protocol) -> Model {
    if api != Responses {
        return model(api);
    }
    Catalog::builtin()
        .unwrap()
        .models()
        .find(|m| m.id().provider() == "openai" && m.id().endpoint() == "coding-responses")
        .unwrap()
        .clone()
}

fn check_private_headers(api: Protocol, headers: &str) {
    let values = |key| header_values(headers, key);
    assert!(values("x-request-id") == ["private-request"]);
    if api == Anthropic {
        assert!(values("x-api-key") == ["private-key"]);
        assert!(values("authorization").is_empty());
        assert!(values("anthropic-version") == ["2023-06-01"]);
    } else {
        assert!(values("authorization") == ["Bearer private-key"]);
        assert!(values("x-api-key").is_empty());
    }
    if api == Responses {
        assert!(values("chatgpt-account-id") == ["private-blue"]);
    } else {
        assert!(values("chatgpt-account-id").is_empty());
    }
}
