//! Offline streaming consumer. Only a confirmed reply can advance a task.
use loushang::ai::*;
use serde_json::Value;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    let mut opts = CallOptions::with_adapter(Stalled);
    opts.timeout = Duration::from_secs(2);
    opts.idle_timeout = Duration::from_millis(100);
    let mut response = stream(model, Context::user("列出检查结果"), opts).await?;
    while let Some(event) = response.next().await {
        if let Event::Text(chunk) = event {
            println!("预览：{chunk}");
        }
    }
    match response.finish().await {
        Ok(answer) if answer.stop == Stop::Complete => println!("报告完成：{}", answer.text),
        Ok(answer) => println!("仍需处理：{:?}", answer.stop),
        Err(CallError::Cancelled) => println!("已停止本地等待，远端执行情况需核实。"),
        Err(CallError::IdleTimeout) => println!("模型长时间没有进展，保留预览，不提交报告。"),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}

struct Stalled;
#[async_trait::async_trait]
impl Adapter for Stalled {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("已检查第一项".into())).await?;
        std::future::pending().await
    }
}
