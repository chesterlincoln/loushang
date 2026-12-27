//! 单个受信宿主。选项和裸适配器都不交给外部调用者。
#![forbid(unsafe_code)]

#[path = "../src/ai/attempt_guard.rs"]
mod permit;
#[path = "attempt_guard/shutdown.rs"]
mod shutdown;

use loushang::ai::{self, *};
use serde_json::Value;
use std::{process::ExitCode, sync::Arc, time::Duration};
use tokio::sync::Notify;

struct Offline(Arc<Notify>);

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        self.0.notify_one();
        std::future::pending().await
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let models = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = models.resolve("lab/writer")?;
    let ready = Arc::new(Notify::new());
    let (options, control) = permit::protect(CallOptions::with_adapter(Offline(ready.clone())))?;
    let cancel = options.cancellation.clone();
    if options.recorder.is_none() {
        println!("本例未配置记录器，没有终态通知接收方。");
    }
    println!("若配置了记录器，停止新借用后仍可接收原调用的终态通知。");
    let call = stream(model, Context::user("核对迁移安排"), options).await?;
    let result = shutdown::revoke(&ready, &control, cancel, call, Duration::from_secs(3)).await;
    if let Err(reason) = result {
        let message = reason.message();
        eprintln!("{message}\n本地收尾未确认。\n请另核实际发送结果。");
        return Ok(ExitCode::FAILURE);
    }
    println!("已确认本地取消，受保护的借用已全部归还。\n请另核实际发送结果。");
    Ok(ExitCode::SUCCESS)
}
