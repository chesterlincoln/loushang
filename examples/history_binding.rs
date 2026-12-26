//! Offline preview of visible history when switching to a namesake route.
use loushang::ai::*;
use serde_json::Value;

struct Local;
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Reasoning("local notes".into())).await?;
        out.emit(Part::Text("visible summary".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let next = catalog.resolve("deepseek/deepseek-v4-pro")?;
    let json = include_str!("../data/lab.json")
        .replace("lab:west:writer", &next.id().to_string())
        .replace("\"reasoning\": false", "\"reasoning\": true");
    let local = Catalog::from_json(&json)?;
    let previous = local.get(next.id())?;
    let reply = complete(
        previous,
        Context::user("status"),
        CallOptions::with_adapter(Local),
    )
    .await?;
    // Only use a synthetic, explicitly shareable summary for this demonstration.
    let mut history = Context::default();
    history.messages.push(reply.into());
    history.messages.push(Message::User("continue".into()));
    let request = HttpAdapter::api_key(next, "offline-example")?.prepare(Request {
        model: next,
        context: &history,
        generation: &Generation::default(),
        streaming: false,
        schema: None,
    })?;
    let shared = &request["body"]["messages"][0];
    if shared.get("reasoning_content").is_some() || shared["content"] != "visible summary" {
        return Err("unexpected history projection".into());
    }
    println!("已保留可分享的摘要，未转发旧绑定的推理。未发送请求。");
    Ok(())
}
