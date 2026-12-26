use loushang::ai::*;
use serde_json::Value;
use std::sync::Arc;

fn coding(c: &Catalog) -> &Model {
    c.models()
        .find(|m| m.id().provider() == "openai" && m.id().endpoint() == "coding-responses")
        .unwrap()
}

fn preview(adapter: &HttpAdapter, model: &Model) -> Result<Value, CallError> {
    adapter.prepare(Request {
        model,
        context: &Context::user("ping"),
        streaming: true,
        generation: &Generation::default(),
        schema: None,
    })
}

#[test]
fn auxiliary_metadata_is_bound_without_entering_the_preview() {
    let catalog = Catalog::builtin().unwrap();
    let model = coding(&catalog);
    let adapter = HttpAdapter::bearer_with_account(model, "token-demo", "acct-DEMO")
        .unwrap()
        .with_request_id("task-1")
        .unwrap();
    let visible = preview(&adapter, model).unwrap();
    assert_eq!(
        visible,
        preview(&HttpAdapter::bearer(model, "other").unwrap(), model).unwrap()
    );
    assert!(matches!(
        adapter.with_request_id("replaced"),
        Err(CallError::InvalidInput)
    ));
    let raw = include_str!("../data/lab.json")
        .replace("lab:west:writer", &model.id().to_string())
        .replace("openai-completions", "openai-responses");
    let outside = Catalog::from_json(&raw).unwrap();
    let same = outside.models().next().unwrap();
    assert_eq!(model.id(), same.id());
    assert!(matches!(
        HttpAdapter::bearer_with_account(same, "x", "acct-DEMO"),
        Err(CallError::Authentication)
    ));
    let bound = HttpAdapter::bearer_with_account(model, "x", "acct-DEMO").unwrap();
    assert_eq!(preview(&bound, same), Err(CallError::Authentication));
}

#[test]
fn metadata_is_bounded_and_rejects_control_characters() {
    let c = Catalog::builtin().unwrap();
    let m = coding(&c);
    for v in [
        "",
        " ",
        "x\r\nX-Key: y",
        "a b",
        "私有",
        "a/b",
        "\0",
        &"a".repeat(129),
    ] {
        assert!(matches!(
            HttpAdapter::bearer_with_account(m, "x", v),
            Err(CallError::Authentication)
        ));
        assert!(matches!(
            HttpAdapter::bearer(m, "x").unwrap().with_request_id(v),
            Err(CallError::InvalidInput)
        ));
    }
    let max = "Aa9_".repeat(32);
    assert!(
        HttpAdapter::bearer_with_account(m, "x", &max)
            .unwrap()
            .with_request_id(&max)
            .is_ok()
    );
    for other in c
        .models()
        .filter(|m| !matches!(m.authentication(), Authentication::OAuthBearer))
    {
        assert!(matches!(
            HttpAdapter::bearer_with_account(other, "x", "account"),
            Err(CallError::Authentication)
        ));
    }
}

struct PrepareOnly(HttpAdapter);
#[async_trait::async_trait]
impl Adapter for PrepareOnly {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.0.prepare(r)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("must not send")
    }
}

struct Reject;
#[async_trait::async_trait]
impl Recorder for Reject {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        let view = request.body.to_string();
        for private in ["acct-private", "trace-private", "token-private"] {
            assert!(!view.contains(private));
        }
        Err(CallError::Recording)
    }
}

#[tokio::test]
async fn recorder_rejection_stops_the_call_without_receiving_identity() {
    let c = Catalog::builtin().unwrap();
    let m = coding(&c);
    let a = HttpAdapter::bearer_with_account(m, "token-private", "acct-private")
        .unwrap()
        .with_request_id("trace-private")
        .unwrap();
    let mut opts = CallOptions::with_adapter(PrepareOnly(a));
    opts.recorder = Some(Arc::new(Reject));
    let (tx, mut rx) = tokio::sync::mpsc::channel(12);
    opts.trace = Some(tx);
    let failure = complete(m, Context::user("ping"), opts).await.unwrap_err();
    assert_eq!(failure, CallError::Recording);
    let mut seen = false;
    while let Some(trace) = rx.recv().await {
        seen = true;
        assert_ne!(trace.stage, Stage::Sending);
        assert!(!format!("{trace:?} {failure:?}").contains("-private"));
    }
    assert!(seen);
}

#[tokio::test]
async fn cancelling_before_start_never_submits_private_headers() {
    let c = Catalog::builtin().unwrap();
    let m = coding(&c);
    let a = HttpAdapter::bearer_with_account(m, "token-private", "acct-private")
        .unwrap()
        .with_request_id("trace-private")
        .unwrap();
    let opts = CallOptions::with_adapter(PrepareOnly(a));
    opts.cancellation.cancel();
    assert_eq!(
        complete(m, Context::user("hello"), opts).await,
        Err(CallError::Cancelled)
    );
}
