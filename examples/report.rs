//! 用三个独立的合成绑定读取同一份否定报告。只在内存中交付固定回复。
use loushang::ai::*;
use serde_json::{Value, json};
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = json!({
        "type": "object",
        "properties": {"passed": {"type": "boolean"}},
        "required": ["passed"],
        "additionalProperties": false
    });
    let mut output = io::stdout().lock();
    for protocol in [
        Protocol::OpenAiCompletions,
        Protocol::OpenAiResponses,
        Protocol::AnthropicMessages,
    ] {
        let catalog = sample(protocol)?;
        let model = catalog.resolve("lab/writer")?;
        let http = HttpAdapter::api_key(model, "offline")?;
        let report = complete_structured(
            model,
            Context::user("这次检查通过了吗？"),
            schema.clone(),
            CallOptions::with_adapter(Offline(http)),
        )
        .await?;
        let passed = report.value["passed"].as_bool().ok_or("缺少检查结论")?;
        writeln!(
            output,
            "{} 离线报告 {}，请核对实际检查记录",
            report.reply.origin().1,
            if passed { "通过" } else { "未通过" }
        )?;
    }
    Ok(output.flush()?)
}

// 仅用于离线演示。实际应用须选用已确认能力和发送权限的绑定。
fn sample(protocol: Protocol) -> Result<Catalog, Box<dyn std::error::Error>> {
    let mut source: Value = serde_json::from_str(include_str!("../data/lab.json"))?;
    let route = &mut source["bindings"][0];
    route["baseUrl"] = json!("https://inference.example.org");
    route["protocol"] = json!(protocol.to_string());
    route["capabilities"]["structuredOutput"] = json!(true);
    Ok(Catalog::from_json(&source.to_string())?)
}

struct Offline(HttpAdapter);

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        self.0.prepare(request)
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text(r#"{"passed":false}"#.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
