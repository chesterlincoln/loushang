//! A local adapter reports partial cumulative counters in separate events.
use loushang::ai::*;
use serde_json::Value;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let m = catalog.resolve("deepseek/deepseek-v4-pro")?;
    for detailed in [false, true] {
        let options = CallOptions::with_adapter(Offline { detailed });
        let answer = complete(m, Context::user("生成提要"), options).await?;
        if let Some(n) = answer.usage.total {
            println!("提供商报告的总量为 {n} 个 token。");
        }
        if let Some(estimate) = answer.cost {
            println!(
                "按本地目录估算 {:.8} {}，以实际账单为准。",
                estimate.total, estimate.currency
            );
        } else {
            println!("缺少分项或价格，费用未知。");
        }
    }
    Ok(())
}

struct Offline {
    detailed: bool,
}
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("离线摘要".into())).await?;
        if self.detailed {
            out.emit(Part::Usage(Usage {
                input: Some(60),
                cache_read: Some(40),
                cache_write: Some(0),
                ..Default::default()
            }))
            .await?;
        }
        out.emit(Part::Usage(Usage {
            output: Some(15),
            reasoning: Some(3),
            total: Some(115),
            ..Default::default()
        }))
        .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
