use loushang::ai::*;
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Preview(HttpAdapter);
#[async_trait::async_trait]
impl Adapter for Preview {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.0.prepare(r)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("must never send")
    }
}
const SECRET: &str = "fixture-auth-only";
struct Inspect(Model, AtomicUsize);
#[async_trait::async_trait]
impl Recorder for Inspect {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(&self, r: Request<'_>, p: Prepared<'_>) -> Result<(), CallError> {
        assert!(r.model == &self.0);
        assert_eq!(p.model, self.0.id());
        assert_eq!(p.body["body"]["model"], self.0.upstream_id());
        assert!(!p.body.to_string().contains(SECRET));
        assert_eq!(r.context.messages, [Message::User("ping".into())]);
        self.1.fetch_add(1, Ordering::SeqCst);
        Err(CallError::Recording)
    }
}
#[tokio::test]
async fn pre_transport_view_matches_each_builtin_http_route() {
    let catalog = Catalog::builtin().unwrap();
    let mut protocols = vec![];
    for m in catalog.models() {
        if !protocols.contains(&m.protocol()) {
            protocols.push(m.protocol());
        }
        let adapter = match m.authentication() {
            Authentication::OAuthBearer => HttpAdapter::bearer(m, SECRET),
            Authentication::ApiKey { .. } => HttpAdapter::api_key(m, SECRET),
            _ => panic!("unsupported fixture"),
        }
        .unwrap();
        let mut o = CallOptions::with_adapter(Preview(adapter));
        let inspect = Arc::new(Inspect(m.clone(), AtomicUsize::new(0)));
        o.recorder = Some(inspect.clone());
        assert_eq!(
            complete(m, Context::user("ping"), o).await,
            Err(CallError::Recording)
        );
        assert_eq!(inspect.1.load(Ordering::SeqCst), 1);
    }
    assert_eq!(protocols.len(), 3);
}

struct RequestTool;
#[async_trait::async_trait]
impl Adapter for RequestTool {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Reasoning("private".into())).await?;
        out.emit(Part::ToolStart {
            index: 0,
            id: "one".into(),
            name: "lookup".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: "{}".into(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

fn observation(r: &Request<'_>) -> Value {
    let [
        Message::User(text),
        Message::Assistant(reply),
        Message::Tool {
            id,
            content,
            failed,
        },
    ] = &r.context.messages[..]
    else {
        panic!("history must contain a full pair")
    };
    serde_json::json!([
        r.context.system,
        r.context.tools[0].name,
        text,
        reply.reasoning,
        reply.calls[0].name,
        reply.calls[0].id,
        id,
        content,
        failed
    ])
}
struct Continuation;
#[async_trait::async_trait]
impl Adapter for Continuation {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(observation(&r))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("found".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
struct History(&'static str, AtomicUsize);
#[async_trait::async_trait]
impl Recorder for History {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(&self, r: Request<'_>, p: Prepared<'_>) -> Result<(), CallError> {
        let expected = serde_json::json!([
            "system", "lookup", "query", self.0, "lookup", "one", "one", "page two", false
        ]);
        assert_eq!(observation(&r), expected);
        assert_eq!(p.body, &expected);
        self.1.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

#[tokio::test]
async fn history_visible_to_policy_is_the_final_tool_pair_after_reasoning_isolation() {
    let model_id = "deepseek:openai-completions:deepseek-v4-pro";
    let src = include_str!("../data/lab.json")
        .replace("lab:west:writer", model_id)
        .replace("\"reasoning\": false", "\"reasoning\": true");
    let custom = Catalog::from_json(&src).unwrap();
    let standard = Catalog::builtin().unwrap();
    let from = custom.resolve(model_id).unwrap();
    let other = standard.resolve(model_id).unwrap();
    assert_eq!(from.id(), other.id());
    assert_ne!(from.base_url(), other.base_url());
    let mut c = Context::user("query");
    c.system = Some("system".into());
    c.tools.push(Tool {
        name: "lookup".into(),
        description: "search".into(),
        parameters: serde_json::json!({"type":"object","properties":{}}),
    });
    let answer = complete(from, c.clone(), CallOptions::with_adapter(RequestTool))
        .await
        .unwrap();
    assert_eq!(answer.reasoning, "private");
    c.messages.push(answer.into());
    c.messages.push(Message::Tool {
        id: "one".into(),
        content: "page two".into(),
        failed: false,
    });
    for (target, private) in [(from, "private"), (other, "")] {
        let audit = Arc::new(History(private, AtomicUsize::new(0)));
        let mut opts = CallOptions::with_adapter(Continuation);
        opts.recorder = Some(audit.clone());
        complete(target, c.clone(), opts).await.unwrap();
        assert_eq!(audit.1.load(Ordering::SeqCst), 1);
    }
}
