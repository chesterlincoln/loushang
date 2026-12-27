//! 本地模拟服务已接受请求，随后失去响应。
use loushang::ai::{
    Adapter, CallError, CallOptions, Catalog, Context, Output, Part, Request, Stage, stream,
};
use serde_json::Value;
use std::io::{self, Write};
struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("尚未完成".into())).await?;
        std::future::pending().await
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    for wait in [true, false] {
        let options = CallOptions::with_adapter(Offline);
        let cancel = options.cancellation.clone();
        let mut reply = stream(model, Context::user("生成摘要"), options).await?;
        let view = reply.monitor();
        reply.next().await.ok_or("模拟流缺少预览")?;
        cancel.cancel();
        if wait {
            if reply.finish().await.err() != Some(CallError::Cancelled) {
                return Err("未得到预期的取消结果".into());
            }
        } else {
            drop(reply)
        }
        let end = view.snapshot();
        if end.stage != Stage::Finished(Err(CallError::Cancelled)) {
            return Err("取消未确认".into());
        }
        let status = if end.worker_joined {
            "已确认退出"
        } else {
            "退出未确认"
        };
        writeln!(io::stdout(), "本地模拟已取消，SDK 任务{status}")?;
    }
    writeln!(io::stdout(), "远端结果仍需核实，请勿自动重发。")?;
    Ok(())
}
