//! 仅在一次本地模拟调用中按授权计量。不向终端展示请求和准备体。
use loushang::ai::{self, CallError, Prepared, Request};
use loushang::harness::context::window::{
    Balance, CapacityError, Count, Room, Window, estimate_text,
};
use loushang::harness::context::window::{Capacity, guard};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    sync::{Arc, Mutex},
};

struct Reading {
    ceiling: u64,
    balance: Arc<Mutex<Option<Balance>>>,
}

impl Capacity for Reading {
    fn select(&self, _: &Request<'_>, _: &Prepared<'_>) -> Result<Window, CallError> {
        Ok(Window {
            percent: 90,
            ceiling: Some(self.ceiling),
        })
    }

    fn count(&self, logical: &Request<'_>) -> Count {
        estimate_text(logical)
    }

    fn checked(
        &self,
        _: &Prepared<'_>,
        assessment: Result<&Room, CapacityError>,
    ) -> Result<(), CallError> {
        let room = assessment.map_err(|_| CallError::Recording)?;
        *self.balance.lock().map_err(|_| CallError::Recording)? = Some(room.balance);
        Ok(())
    }
}

struct Counter;
#[async_trait::async_trait]
impl ai::Adapter for Counter {
    fn prepare(&self, input: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"messages":input.context.messages.len()}))
    }
    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        out.emit(ai::Part::Text("已生成盘点摘要".into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

// 原有策略只允许这个合成任务的一次准备，不承担产品的实际授权或归档。
#[async_trait::async_trait]
impl ai::Recorder for Counter {
    async fn record(&self, ask: Prepared<'_>) -> Result<(), CallError> {
        if ask.body == &json!({"messages":1}) && ask.attempt == 1 {
            Ok(())
        } else {
            Err(CallError::Recording)
        }
    }
}

async fn try_window(
    model: &ai::Model,
    ceiling: u64,
) -> Result<&'static str, Box<dyn std::error::Error>> {
    let balance = Arc::default();
    let policy = Reading {
        ceiling,
        balance: Arc::clone(&balance),
    };
    let mut options = ai::CallOptions::with_adapter(Counter);
    options.generation.max_output_tokens = Some(512);
    options.recorder = Some(guard(Arc::new(Counter), policy));
    let answer = ai::complete(model, ai::Context::user("汇总库存"), options).await;
    let result = *balance.lock().map_err(|_| "未取得容量判断")?;
    match (answer, result) {
        (Err(CallError::Recording), Some(Balance::Short(_))) => Ok("预留输出后输入超限，未发送。"),
        (Ok(reply), Some(Balance::Available(_))) if reply.text == "已生成盘点摘要" => {
            Ok("输入通过估算与原检查，已取得离线摘要。")
        }
        _ => Err("无法确认调用结果".into()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = ai::Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    for ceiling in [512, 8192] {
        let line = try_window(model, ceiling).await?;
        writeln!(io::stdout().lock(), "{line}")?;
    }
    Ok(())
}
