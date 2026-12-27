//! Reuse the AI test listener. No product endpoint can receive a test request.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::SeqCst},
};
use tokio::net::TcpListener;

struct Revocation {
    active: AtomicBool,
    facts: Mutex<Vec<Transport>>,
}

#[async_trait::async_trait]
impl Recorder for Revocation {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        assert!(!p.body.to_string().contains("private-"));
        self.active.store(false, SeqCst);
        Ok(())
    }
    fn finished_with_transport(&self, _: Outcome<'_>, attempts: &[Transport]) {
        *self.facts.lock().unwrap() = attempts.to_vec();
    }
}

fn local(model: &Model, key: &str, url: &str) -> HttpAdapter {
    let mut adapter = HttpAdapter::api_key(model, key).unwrap();
    adapter.endpoint = url.to_owned();
    adapter
}

#[tokio::test]
async fn revocation_at_record_commit_stops_the_first_send() {
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/chat/completions", target.local_addr().unwrap());
    let m = model(Chat);
    let host = Arc::new(Revocation {
        active: AtomicBool::new(true),
        facts: Mutex::default(),
    });
    let bound = local(&m, "private-key", &url);
    let grant = host.clone();
    let bound = bound
        .with_authorization("private-user", move |_, actual, account| {
            grant.active.load(SeqCst) && actual == url && account == "private-user"
        })
        .unwrap();
    let mut opts = CallOptions::with_adapter(bound);
    opts.recorder = Some(host.clone());
    opts.max_attempts = 2;
    let (trace, mut events) = tokio::sync::mpsc::channel(16);
    opts.trace = Some(trace);
    refused_before_connect(&m, opts, &target).await;
    assert!(!host.active.load(SeqCst));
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
    let address =
        |peer: &TcpListener| format!("http://{}/chat/completions", peer.local_addr().unwrap());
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
        for peer in [&original, &replacement] {
            assert!(
                tokio::time::timeout(Duration::from_millis(50), peer.accept())
                    .await
                    .is_err()
            );
        }
    };
    tokio::time::timeout(Duration::from_secs(8), trial)
        .await
        .unwrap();
}

#[tokio::test]
async fn expired_at_the_boundary_never_reaches_the_recorder_or_peer() {
    use std::sync::atomic::AtomicU64;
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/chat/completions", target.local_addr().unwrap());
    let m = model(Chat);
    let clock = Arc::new(AtomicU64::new(9));
    let now = clock.clone();
    let adapter = local(&m, "private-expired", &url)
        .with_authorization("blue", move |_, actual, account| {
            actual == url && account == "blue" && now.load(SeqCst) < 10
        })
        .unwrap();
    let record = Arc::new(Captured::default());
    let mut opts = CallOptions::with_adapter(adapter);
    opts.recorder = Some(record.clone());
    clock.store(10, SeqCst);
    refused_before_connect(&m, opts, &target).await;
    assert!(record.0.lock().unwrap().is_none());
    assert_eq!(Arc::strong_count(&clock), 1);
}

async fn refused_before_connect(model: &Model, opts: CallOptions, target: &TcpListener) {
    tokio::select! {
        result = complete(model, Context::user("check"), opts) => assert_eq!(result, Err(CallError::Authentication)),
        _ = target.accept() => panic!("connection without permission"),
        _ = tokio::time::sleep(peer::WAIT) => panic!("missing terminal result"),
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(50), target.accept())
            .await
            .is_err()
    );
}
