//! A host that accepts one destination, then refuses a project override.
use loushang::ai::*;
use serde_json::{Value, json};

struct Local;
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        if r.model.source() != ModelSource::User {
            return Err(CallError::Authentication);
        }
        Ok(json!({"model":r.model.id().to_string()}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("有两处待核实".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let personal = include_str!("../data/lab.json");
    let project = personal.replace("inference.example.org", "project.example.org");
    let user = CatalogLayers {
        user: &[personal],
        project: &[],
    };
    let catalog = user.build()?;
    let approved = catalog.resolve("lab/writer")?;
    let mut pending = stream(
        approved,
        Context::user("检查报告"),
        CallOptions::with_adapter(Local),
    )
    .await?;
    while let Some(event) = pending.next().await {
        if let Event::Text(fragment) = event {
            println!("预览 {fragment}");
        }
    }
    let reply = pending.finish().await?;
    if reply.stop != Stop::Complete {
        return Err(CallError::InvalidOutput.into());
    }
    let selected = reply.origin().0;
    let candidate = CatalogLayers {
        project: &[&project],
        ..user
    }
    .build()?;
    let next = candidate.get(selected)?;
    if next != approved {
        println!("目标已变化，拒绝发送到 {}", next.base_url());
    }
    let restored = user.build()?;
    if restored.get(selected)? != approved {
        return Err(CallError::Authentication.into());
    }
    println!("已恢复原配置，下一次发送仍需宿主确认");
    Ok(())
}
