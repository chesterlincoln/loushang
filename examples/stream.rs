//! A deterministic local provider keeps this example offline.
use loushang::ai::{self, CallOptions, Catalog, Context, Event};
use serde_json::{Value, json};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("deepseek:deepseek-v4-pro")?;
    let options = CallOptions::with_adapter(Local);
    let mut reply = ai::stream(model, Context::user("说你好"), options).await?;
    while let Some(event) = reply.next().await {
        if let Event::Text(chunk) = event {
            print!("{chunk}");
        }
    }
    let result = reply.finish().await?;
    let (model_id, protocol) = result.origin();
    println!("\n{model_id} · {protocol} · {:?}", result.stop);
    let schema = json!({"type":"object","required":["language"],"properties":{"language":{"type":"string"}}});
    let detection = ai::complete_structured(
        model,
        Context::user(format!("判断语言 {}", result.text)),
        schema,
        CallOptions::with_adapter(Local),
    )
    .await?;
    println!("语言 {}", detection.value["language"]);
    Ok(())
}

struct Local;

#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, request: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Ok(json!({"model":request.model.upstream_id(),"structured":request.schema.is_some()}))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        if body["structured"] == true {
            out.emit(ai::Part::Text(r#"{"language":"zh"}"#.into()))
                .await?;
        } else {
            out.emit(ai::Part::Text("你好，".into())).await?;
            out.emit(ai::Part::Text("Loushang".into())).await?;
        }
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}
