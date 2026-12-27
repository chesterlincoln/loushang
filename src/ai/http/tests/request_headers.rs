use super::*;

#[tokio::test]
async fn private_headers_are_unique_case_preserving_and_never_in_the_record() {
    let c = Catalog::builtin().unwrap();
    let m = c
        .models()
        .find(|m| m.id().endpoint() == "coding-responses")
        .unwrap();
    for account in [false, true] {
        for request in [false, true] {
            let mut adapter = if account {
                HttpAdapter::bearer_with_account(m, "Token-Q", "Account-A1")
            } else {
                HttpAdapter::bearer(m, "Token-Q")
            }
            .unwrap();
            if request {
                adapter = adapter.with_request_id("Call-A1").unwrap();
            }
            for value in [adapter.account.as_ref(), adapter.request_id.as_ref()]
                .into_iter()
                .flatten()
            {
                assert!(value.is_sensitive());
            }
            let (local, peer) = server(m, "200 OK", tool_result(Responses, true));
            adapter.endpoint = local.endpoint;
            let capture = std::sync::Arc::new(Captured::default());
            let mut opts = CallOptions::with_adapter(adapter);
            opts.recorder = Some(capture.clone());
            let mut ctx = Context::user("inspect");
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "read".into(),
                parameters: json!({"type":"object"}),
            });
            let pending = stream(m, ctx, opts).await.unwrap();
            let view = pending.monitor();
            let answer = pending.finish().await.unwrap();
            let (headers, body) = peer.join().unwrap();
            assert_eq!(header_values(&headers, "authorization"), ["Bearer Token-Q"]);
            assert_eq!(
                header_values(&headers, "chatgpt-account-id"),
                if account { vec!["Account-A1"] } else { vec![] }
            );
            assert_eq!(
                header_values(&headers, "x-request-id"),
                if request { vec!["Call-A1"] } else { vec![] }
            );
            let prepared = capture.0.lock().unwrap().take().unwrap();
            assert_eq!(body, serde_json::to_vec(&prepared["body"]).unwrap());
            let visible = format!("{prepared} {:?} {answer:?}", view.snapshot());
            for value in ["Token-Q", "Account-A1", "Call-A1"] {
                assert!(!visible.contains(value));
            }
        }
    }
}

#[tokio::test]
async fn api_key_call_can_be_correlated_without_an_account() {
    let m = model(Chat);
    let (a, peer) = server(
        &m,
        "200 OK",
        json!({"choices":[{"message":{"content":"ok"},"finish_reason":"stop"}]}).to_string(),
    );
    let opts = CallOptions::with_adapter(a.with_request_id("Ref_1.2").unwrap());
    complete(&m, Context::user("hello"), opts).await.unwrap();
    let (headers, _) = peer.join().unwrap();
    assert_eq!(header_values(&headers, "x-request-id"), ["Ref_1.2"]);
    assert_eq!(
        header_values(&headers, "authorization"),
        ["Bearer fAkE-TokEN"]
    );
    assert!(header_values(&headers, "chatgpt-account-id").is_empty());
}

#[tokio::test]
async fn retry_keeps_identity_but_does_not_publish_it() {
    let c = Catalog::builtin().unwrap();
    let m = c
        .models()
        .find(|m| m.id().endpoint() == "coding-responses")
        .unwrap();
    let mut adapter = HttpAdapter::bearer_with_account(m, "Token-Private", "Account-Private")
        .unwrap()
        .with_request_id("Call-Private")
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    adapter.endpoint = format!("http://{}/responses", listener.local_addr().unwrap());
    let (tx, rx) = tokio::sync::oneshot::channel();
    thread::spawn(move || {
        let first = serve_once(&listener, "503 Unavailable", "Token-Private");
        let reply = json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"ok"}]}]});
        let second = serve_once(&listener, "200 OK", &reply.to_string());
        let _ = tx.send([first, second]);
    });
    let (trace, mut events) = tokio::sync::mpsc::channel(20);
    let mut opts = CallOptions::with_adapter(adapter);
    opts.max_attempts = 2;
    opts.trace = Some(trace);
    let reply = complete(m, Context::user("check"), opts).await.unwrap();
    assert_eq!(reply.text, "ok");
    let requests = tokio::time::timeout(Duration::from_secs(3), rx)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(requests[0].1, requests[1].1);
    for (headers, _) in requests {
        assert_eq!(
            header_values(&headers, "authorization"),
            ["Bearer Token-Private"]
        );
        assert_eq!(
            header_values(&headers, "chatgpt-account-id"),
            ["Account-Private"]
        );
        assert_eq!(header_values(&headers, "x-request-id"), ["Call-Private"]);
    }
    let mut retry = false;
    while let Some(event) = events.recv().await {
        assert!(!format!("{event:?}").contains("-Private"));
        retry |= event.stage == Stage::Retry;
    }
    assert!(retry);
}

#[derive(Default)]
struct Hold {
    recorded: tokio::sync::Notify,
    release: tokio::sync::Notify,
    input: Captured,
}

#[async_trait::async_trait]
impl Recorder for Hold {
    async fn record(&self, prepared: Prepared<'_>) -> Result<(), CallError> {
        self.input.record(prepared).await?;
        self.recorded.notify_one();
        self.release.notified().await;
        Ok(())
    }
}

fn account(model: &Model, endpoint: &str, owner: &str) -> HttpAdapter {
    let mut adapter = HttpAdapter::bearer_with_account(
        model,
        format!("token-{owner}"),
        &format!("account-{owner}"),
    )
    .unwrap()
    .with_request_id(&format!("operation-{owner}"))
    .unwrap();
    adapter.endpoint = endpoint.to_owned();
    adapter
}

async fn receive(listener: &tokio::net::TcpListener) -> (String, Vec<u8>) {
    let (socket, _) = listener.accept().await.unwrap();
    let socket = socket.into_std().unwrap();
    socket.set_nonblocking(false).unwrap();
    tokio::task::spawn_blocking(move || {
        let reply = json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"ok"}]}]});
        serve_connection(socket,"200 OK",&reply.to_string())
    }).await.unwrap()
}

fn check_owner((headers, body): (String, Vec<u8>), owner: &str, other: &str, input: &Captured) {
    let prepared = input.0.lock().unwrap().take().unwrap();
    assert_eq!(body, serde_json::to_vec(&prepared["body"]).unwrap());
    let payload = prepared.to_string();
    assert_eq!(
        prepared["body"]["input"],
        json!([{"role": "user", "content": format!("question-{owner}")}])
    );
    assert!(!payload.contains(&format!("question-{other}")));
    for (name, prefix) in [
        ("authorization", "Bearer token"),
        ("chatgpt-account-id", "account"),
        ("x-request-id", "operation"),
    ] {
        assert_eq!(header_values(&headers, name), [format!("{prefix}-{owner}")]);
    }
    for private in ["token-", "account-", "operation-"] {
        assert!(!payload.contains(private));
    }
}

#[tokio::test]
async fn changing_account_does_not_rebind_a_recorded_request() {
    use std::sync::Arc;
    let catalog = Catalog::builtin().unwrap();
    let model = catalog
        .models()
        .find(|m| m.id().endpoint() == "coding-responses")
        .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/responses", listener.local_addr().unwrap());
    let old = Arc::new(Hold::default());
    let new = Arc::new(Captured::default());
    let mut first = CallOptions::with_adapter(account(model, &endpoint, "alice"));
    first.recorder = Some(old.clone());
    let original = complete(model, Context::user("question-alice"), first);
    let changed = async {
        old.recorded.notified().await;
        let mut second = CallOptions::with_adapter(account(model, &endpoint, "bob"));
        second.recorder = Some(new.clone());
        let answer = complete(model, Context::user("question-bob"), second)
            .await
            .unwrap();
        old.release.notify_one();
        answer
    };
    let peer = async { (receive(&listener).await, receive(&listener).await) };
    let (first, second, (early, late)) = tokio::time::timeout(Duration::from_secs(10), async {
        tokio::join!(original, changed, peer)
    })
    .await
    .unwrap();
    assert_eq!(first.unwrap().text, "ok");
    assert_eq!(second.text, "ok");
    check_owner(early, "bob", "alice", &new);
    check_owner(late, "alice", "bob", &old.input);
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
}
