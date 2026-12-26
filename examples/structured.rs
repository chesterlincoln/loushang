//! 用本地适配器演示如何接收一份可核查的检查结果。
use loushang::ai::*;
use serde_json::{Value, json};

struct Fixture(&'static str);

#[async_trait::async_trait]
impl Adapter for Fixture {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text(self.0.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog
        .models()
        .find(|m| m.capabilities().structured_output)
        .ok_or("需要支持结构化结果的模型")?;
    let schema =
        json!({"type":"object","required":["passed"],"properties":{"passed":{"type":"boolean"}}});
    for body in [r#"{"passed":false}"#, r#"{"passed":false,"passed":true}"#] {
        let answer = complete_structured(
            model,
            Context::user("检查是否通过"),
            schema.clone(),
            CallOptions::with_adapter(Fixture(body)),
        )
        .await;
        match answer {
            Ok(report) => println!("模型报告 passed = {}，仍需独立核验", report.value["passed"]),
            Err(CallError::InvalidOutput) => println!("报告格式不可信，保留待核实状态"),
            Err(other) => return Err(other.into()),
        }
    }
    Ok(())
}
