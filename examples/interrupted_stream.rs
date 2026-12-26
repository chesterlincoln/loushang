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
    let mut preview = String::new();
    while let Some(event) = pending.next().await {
        if let Event::Text(text) = event {
            preview.push_str(&text);
            println!("尚未确认的预览 {text}");
        }
    }
    match pending.finish().await {
        Err(CallError::Protocol) => {}
        Err(other) => return Err(other.into()),
        Ok(_) => return Err("预期断流，却收到了正式结果".into()),
    }
    let status = view.snapshot();
    if status.stage != Stage::Finished(Err(CallError::Protocol))
        || status.attempt != 1
        || status.usage.input != Some(12)
        || preview != "建议修改"
    {
        return Err("断流预览、终态、尝试次数或用量不符".into());
    }
    println!(
        "未收到可信结果，丢弃预览。已报告输入用量 {:?}",
        status.usage.input
    );
    Ok(())
}
