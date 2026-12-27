#![forbid(unsafe_code)]
#[path = "../examples/session_switch/host.rs"]
mod host;
use host::*;
use loushang::ai::*;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::time::timeout;

async fn stale(host: &Host, queued: Approved) {
    let inbox = Inbox::default();
    let result = host.start(queued, &inbox).await;
    assert!(
        matches!(result, Err(CallError::Authentication)),
        "expected stale authorization"
    );
    assert_eq!(inbox.counts(), (0, 0, 0));
}

#[tokio::test]
async fn deleting_project_does_not_restore_permission() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let before = host.model().clone();
    let queued = host.approve("obsolete", None).unwrap();
    let other = sample(PROJECT);
    host.refresh(&config, &[&other], Account::Blue, true)
        .unwrap();
    assert_eq!(host.model().source(), ModelSource::Project);
    let replaced = host.approve("project", None).unwrap();
    host.refresh(&config, &[], Account::Blue, true).unwrap();
    assert_eq!(host.model(), &before);
    assert_eq!(host.model().source(), ModelSource::User);
    stale(&host, queued).await;
    stale(&host, replaced).await;
    send_one(&host, "fresh", None, json!([["user", "fresh"]])).await;
}

async fn send_one(host: &Host, text: &str, excerpt: Option<&str>, expected: Value) -> Reply {
    let inbox = Inbox::default();
    let queued = host.approve(text, excerpt).unwrap();
    let reply = host
        .start(queued, &inbox)
        .await
        .unwrap()
        .finish()
        .await
        .unwrap();
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(reply.origin(), (host.model().id(), host.model().protocol()));
    assert_eq!(
        inbox.received(),
        [(host.model().clone(), host.account(), expected)]
    );
    assert_eq!(inbox.counts(), (1, 1, 1));
    assert_eq!(inbox.owners(), 1);
    reply
}

#[tokio::test]
async fn project_published_inside_old_send() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let original = host.model().clone();
    let declared = if std::env::var("PROTOCOL").as_deref() == Ok("openai-responses") {
        Protocol::OpenAiResponses
    } else {
        Protocol::OpenAiCompletions
    };
    assert_eq!(original.protocol(), declared);
    let old = Inbox::paused();
    let stale_queued = host.approve("obsolete", None).unwrap();
    let pending = host
        .start(host.approve("first", None).unwrap(), &old)
        .await
        .unwrap();
    timeout(Duration::from_secs(3), old.entered())
        .await
        .unwrap();
    assert_eq!(old.counts(), (1, 1, 0));
    let other = sample(PROJECT);
    host.refresh(&config, &[&other], Account::Blue, true)
        .unwrap();
    assert_eq!(host.model().id(), original.id());
    assert_eq!(host.model().source(), ModelSource::Project);
    assert_eq!(host.model().base_url(), "https://other.example.org/v1");
    assert_eq!(original.base_url(), "https://inference.example.org/v1");
    stale(&host, stale_queued).await;
    let second = send_one(&host, "second", None, json!([["user", "second"]])).await;
    assert_eq!(second.text, "project-confirmed");
    assert_eq!(old.counts(), (1, 1, 0));
    old.release();
    let reply = pending.finish().await.unwrap();
    assert_eq!(reply.text, "selected | omitted");
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(reply.origin(), (original.id(), original.protocol()));
    assert_eq!(old.counts(), (1, 1, 1));
    assert_eq!(
        old.received(),
        [(original, Account::Blue, json!([["user", "first"]]))]
    );
    assert_eq!(old.owners(), 1);
    assert_eq!(host.model().source(), ModelSource::Project);
}

// Negative control outside Host: an equally declared model cannot distinguish
// accounts. Reject in prepare immediately after checking synthetic markers.
struct Inspect(Account, std::sync::Arc<std::sync::atomic::AtomicUsize>);
#[async_trait::async_trait]
impl Adapter for Inspect {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        assert_eq!(self.0, Account::Gold);
        assert!(matches!(&r.context.messages[..],
            [Message::User(first),Message::Assistant(reply),Message::User(next)]
            if first=="old" && next=="new" && reply.reasoning=="synthetic-note" && reply.text=="selected | omitted"));
        self.1.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Err(CallError::InvalidInput)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("prepare rejected this synthetic request")
    }
}

#[tokio::test]
async fn same_model_new_account_needs_reconstruction() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let before = host.model().clone();
    let reply = send_one(&host, "old", None, json!([["user", "old"]])).await;
    assert_eq!(reply.reasoning, "synthetic-note");
    let queued = host.approve("next", Some(&reply.text)).unwrap();
    host.refresh(&config, &[], Account::Gold, true).unwrap();
    assert_eq!(host.model(), &before);
    assert_eq!(host.account(), Account::Gold);
    stale(&host, queued).await;
    let mut full = Context::user("old");
    full.messages.push(reply.clone().into());
    full.messages.push(Message::User("new".into()));
    let observed = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let opts = CallOptions::with_adapter(Inspect(host.account(), observed.clone()));
    assert_eq!(
        complete(host.model(), full, opts).await,
        Err(CallError::InvalidInput)
    );
    assert_eq!(observed.load(std::sync::atomic::Ordering::SeqCst), 1);
    let selected = reply.text.split_once(" | ").unwrap().0;
    send_one(
        &host,
        "new",
        Some(selected),
        json!([["assistant", "selected"], ["user", "new"]]),
    )
    .await;
}

#[tokio::test]
async fn excerpt_refusal_is_not_permission_to_drop_it() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let queued = host.approve("next", Some("selected")).unwrap();
    host.refresh(&config, &[], Account::Blue, false).unwrap();
    stale(&host, queued).await;
    let inbox = Inbox::default();
    let approved = host.approve("next", Some("selected")).unwrap();
    assert!(matches!(
        host.start(approved, &inbox).await,
        Err(CallError::Unsupported)
    ));
    assert_eq!(inbox.counts(), (0, 0, 0));
    assert_eq!(inbox.owners(), 1);
    send_one(
        &host,
        "new standalone task",
        None,
        json!([["user", "new standalone task"]]),
    )
    .await;
}

#[tokio::test]
async fn failed_refresh_is_read_only_until_rebuilt() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let before = host.model().clone();
    for invalid in [false, true] {
        let queued = host.approve("before failure", None).unwrap();
        let saved = host.approve("after recovery", None).unwrap();
        let missing = declaration("lab:west:reader", PERSONAL);
        let result = if invalid {
            host.refresh(&config, &["{}"], Account::Gold, true)
        } else {
            host.refresh(&missing, &[], Account::Gold, true)
        };
        if invalid {
            assert!(matches!(result, Err(CatalogError::InvalidData { .. })));
        } else {
            assert_eq!(result, Err(CatalogError::NotFound));
        }
        assert_eq!(host.model(), &before);
        assert_eq!(host.account(), Account::Blue);
        stale(&host, queued).await;
        assert!(matches!(
            host.approve("blocked", None),
            Err(CallError::Authentication)
        ));
        host.refresh(&config, &[], Account::Blue, true).unwrap();
        stale(&host, saved).await;
        send_one(&host, "recovered", None, json!([["user", "recovered"]])).await;
    }
}

#[tokio::test]
async fn equal_rebuild_and_unrelated_host_are_not_the_issuer() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Gold, true).unwrap();
    let other = Host::open(&config, Account::Gold, true).unwrap();
    stale(&other, host.approve("misrouted", None).unwrap()).await;
    let queued = host.approve("obsolete", None).unwrap();
    host.refresh(&config, &[], Account::Gold, true).unwrap();
    stale(&host, queued).await;
}

#[tokio::test]
async fn abort_paused_stream_releases_adapter() {
    let host = Host::open(&sample(PERSONAL), Account::Blue, true).unwrap();
    let inbox = Inbox::paused();
    let approved = host.approve("first", None).unwrap();
    let pending = host.start(approved, &inbox).await.unwrap();
    timeout(Duration::from_secs(3), inbox.entered())
        .await
        .unwrap();
    assert_eq!(inbox.counts(), (1, 1, 0));
    assert!(inbox.owners() > 1);
    drop(pending);
    timeout(Duration::from_secs(3), async {
        while inbox.owners() > 1 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(inbox.owners(), 1);
    assert_eq!(inbox.counts(), (1, 1, 0));
}

// 当前线程无其他执行者，start 同步完成准备，直到首次让出才可能进入 send。
#[tokio::test(flavor = "current_thread")]
async fn published_before_first_poll_does_not_retarget_started_call() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let original = host.model().clone();
    let inbox = Inbox::default();
    let approved = host.approve("prepared", None).unwrap();
    let pending = host.start(approved, &inbox).await.unwrap();
    assert_eq!(inbox.counts(), (1, 0, 0));
    host.refresh(&config, &[&sample(PROJECT)], Account::Gold, true)
        .unwrap();
    assert_eq!(inbox.counts(), (1, 0, 0));
    let reply = pending.finish().await.unwrap();
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(reply.text, "selected | omitted");
    assert_eq!(reply.origin(), (original.id(), original.protocol()));
    assert_eq!(
        inbox.received(),
        [(original, Account::Blue, json!([["user", "prepared"]]))]
    );
    assert_eq!(inbox.counts(), (1, 1, 1));
    assert_eq!(inbox.owners(), 1);
    assert_eq!(host.account(), Account::Gold);
    assert_eq!(host.model().source(), ModelSource::Project);
}

#[tokio::test]
async fn empty_bindings_block_new_requests_but_leave_active_stream_alone() {
    let config = sample(PERSONAL);
    let mut host = Host::open(&config, Account::Blue, true).unwrap();
    let original = host.model().clone();
    let queued = host.approve("queued", None).unwrap();
    let old = Inbox::paused();
    let approved = host.approve("in flight", None).unwrap();
    let pending = host.start(approved, &old).await.unwrap();
    timeout(Duration::from_secs(3), old.entered())
        .await
        .unwrap();
    assert_eq!(
        host.refresh(&config, &[r#"{"bindings":[]}"#], Account::Gold, true),
        Err(CatalogError::InvalidCatalog)
    );
    assert_eq!(host.model(), &original);
    assert_eq!(host.account(), Account::Blue);
    stale(&host, queued).await;
    assert_eq!(old.counts(), (1, 1, 0));
    old.release();
    let reply = pending.finish().await.unwrap();
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(reply.text, "selected | omitted");
    assert_eq!(old.counts(), (1, 1, 1));
    assert_eq!(
        old.received(),
        [(original, Account::Blue, json!([["user", "in flight"]]))]
    );
    assert_eq!(old.owners(), 1);
    assert!(matches!(
        host.approve("blocked", None),
        Err(CallError::Authentication)
    ));
    host.refresh(&config, &[], Account::Gold, true).unwrap();
    assert_eq!(host.account(), Account::Gold);
    send_one(&host, "new", None, json!([["user", "new"]])).await;
}
