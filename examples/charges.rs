//! 一次业务请求。重试前没有收到用量，无法据此认定免费。
use loushang::ai::*;
use serde_json::Value;
use std::{
    io::{self, Write},
    sync::atomic::{AtomicBool, Ordering},
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("deepseek/deepseek-v4-pro")?;
    let mut options = CallOptions::with_adapter(Local(true.into()));
    options.max_attempts = 2;
    let reply = stream(model, Context::user("生成提要"), options).await?;
    let progress = reply.monitor();
    let answer = reply.finish().await?;
    display(progress.snapshot().attempt, answer)?;
    Ok(())
}

fn display(attempts: u16, answer: Reply) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "模拟请求，共尝试 {attempts} 次。")?;
    if let Some(n) = answer.usage.total {
        writeln!(out, "本次回复共 {n} token。")?;
    }
    if let Some(cost) = answer.cost {
        writeln!(out, "回复估价 {} {}", cost.total, cost.currency)?;
    } else {
        writeln!(out, "回复估价未知。")?;
    }
    writeln!(out, "首次尝试费用未知，请核对账单。")?;
    out.flush()
}

struct Local(AtomicBool);
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if self.0.swap(false, Ordering::SeqCst) {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("提要".into())).await?;
        out.emit(Part::Usage(Usage {
            input: Some(60),
            cache_read: Some(40),
            cache_write: Some(0),
            output: Some(15),
            reasoning: Some(3),
            total: Some(115),
        }))
        .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
