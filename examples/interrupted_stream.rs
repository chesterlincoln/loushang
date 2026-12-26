//! 模拟解码失败，展示如何从公开入口区分预览、已发布用量和正式结果。
use loushang::ai::*;
use serde_json::Value;

struct Interrupted;
#[async_trait::async_trait]
impl Adapter for Interrupted {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Usage(Usage {
            input: Some(12),
            ..Usage::default()
        }))
        .await?;
        out.emit(Part::Text("建议修改".into())).await?;
        Err(CallError::Protocol)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("deepseek:deepseek-v4-pro")?;
    let mut pending = stream(
        model,
        Context::user("检查修改建议"),
        CallOptions::with_adapter(Interrupted),
    )
    .await?;
    let view = pending.monitor();
    while let Some(event) = pending.next().await {
        if let Event::Text(text) = event {
            println!("尚未确认的预览 {text}");
        }
    }
    match pending.finish().await {
        Ok(reply) => println!("收到最终结果 {:?}", reply.stop),
        Err(CallError::Protocol | CallError::Limit) => {
            println!(
                "未收到可信结果，丢弃预览。已报告输入用量 {:?}",
                view.snapshot().usage.input
            );
        }
        Err(other) => return Err(other.into()),
    }
    Ok(())
}
