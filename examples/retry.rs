//! Only retry a provider failure when the adapter can classify it.
use loushang::ai::*;
use serde_json::Value;
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let models = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = models.resolve("lab/writer")?;
    let mut options = CallOptions::with_adapter(LostReceipt);
    options.max_attempts = 2;
    match complete(model, Context::user("整理会议纪要"), options).await {
        Ok(reply) => println!("收到回复，结束原因 {:?}", reply.stop),
        Err(CallError::OutcomeUnknown) => println!("未收到确认，先核实服务端记录，避免重复提交。"),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
struct LostReceipt;
#[async_trait::async_trait]
impl Adapter for LostReceipt {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        println!("发送一次测试请求（离线模拟）");
        Err(CallError::OutcomeUnknown)
    }
}
