//! 离线替身。只模拟声明支持结构化输出的 Messages 编码和最后一步交付。
use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};

pub fn binding(protocol: &str, supported: bool) -> Result<Model, Box<dyn std::error::Error>> {
    let mut source: Value = serde_json::from_str(include_str!("../../data/lab.json"))?;
    let route = &mut source["bindings"][0];
    route["protocol"] = json!(protocol);
    let caps = &mut route["capabilities"];
    caps["structuredOutput"] = json!(supported);
    caps["reasoning"] = json!(true);
    caps["reasoningEfforts"] = json!(["high"]);
    let catalog = Catalog::from_json(&source.to_string())?;
    Ok(catalog.resolve("lab/writer")?.clone())
}

pub fn schema() -> Value {
    json!({
        "type": "object", "required":["passed"], "additionalProperties":false,
        "properties":{"passed":{"type":"boolean"}}
    })
}

pub struct Local {
    pub body: Arc<OnceLock<Value>>,
    pub text: &'static str,
    pub stop: Stop,
}

#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let http = HttpAdapter::api_key(request.model, "offline")?;
        if let (Protocol::AnthropicMessages, Some(schema)) =
            (request.model.protocol(), request.schema)
        {
            request.preflight()?;
            let mut preview = http.prepare(Request {
                schema: None,
                ..request
            })?;
            preview["body"]["output_config"]["format"] =
                json!({"type":"json_schema","schema":schema});
            Ok(preview)
        } else {
            http.prepare(request)
        }
    }

    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        self.body
            .set(prepared["body"].clone())
            .map_err(|_| CallError::Protocol)?;
        out.emit(Part::Text(self.text.into())).await?;
        out.emit(Part::End(self.stop)).await
    }
}
