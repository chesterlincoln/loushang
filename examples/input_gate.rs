//! A trusted host approves one route. The local adapter never uses a network.
use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::Arc;
struct Approved(Model);
#[async_trait::async_trait]
impl Recorder for Approved {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        // No route, no approval.
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        input: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        if input.model != &self.0
            || prepared.model != self.0.id()
            || prepared.body["model"] != input.model.upstream_id()
        {
            return Err(CallError::Recording);
        }
        println!(
            "核对通过，尝试 {}，消息 {} 条",
            prepared.attempt,
            input.context.messages.len()
        );
        // A persistent host must await its commit here before returning Ok.
        Ok(())
    }
}
struct Local;
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, input: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"model":input.model.upstream_id()}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = include_str!("../data/lab.json");
    let catalog = Catalog::from_json(source)?;
    let approved = catalog.resolve("lab/writer")?;
    let mut options = CallOptions::with_adapter(Local);
    options.recorder = Some(Arc::new(Approved(approved.clone())));
    let prompt = Context::user("核对演示文稿标题");
    complete(approved, prompt.clone(), options.clone()).await?;
    let changed =
        Catalog::from_json(&source.replace("inference.example.org", "other.example.org"))?;
    let candidate = changed.resolve("lab/writer")?;
    assert_eq!(candidate.id(), approved.id());
    match complete(candidate, prompt, options).await {
        Err(CallError::Recording) => println!("路由变化，停止发送，须重新确认"),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("未阻止未经批准的路由".into()),
    }
    Ok(())
}
