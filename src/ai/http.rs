//! In-memory route prototype. No network access.
use super::*;
use serde_json::{Value, json};

pub struct HttpAdapter {
    model: Model,
    secret: String,
    bearer: bool,
}

impl HttpAdapter {
    pub fn api_key(model: &Model, key: impl Into<String>) -> Result<Self, CallError> {
        Self::new(model, key.into(), false)
    }
    pub fn bearer(model: &Model, token: impl Into<String>) -> Result<Self, CallError> {
        Self::new(model, token.into(), true)
    }
    fn new(model: &Model, secret: String, bearer: bool) -> Result<Self, CallError> {
        if secret.is_empty()
            || !secret.bytes().all(|b| b.is_ascii_graphic())
            || matches!(
                (model.authentication(), bearer),
                (Authentication::ApiKey { .. }, true) | (Authentication::OAuthBearer, false)
            )
        {
            return Err(CallError::Authentication);
        }
        Ok(Self {
            model: model.clone(),
            secret,
            bearer,
        })
    }
}
#[async_trait::async_trait]
impl Adapter for HttpAdapter {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let m = &self.model;
        if r.model.id() != m.id()
            || r.model.protocol() != m.protocol()
            || r.model.base_url() != m.base_url()
            || r.model.is_builtin() != m.is_builtin()
            || r.model.upstream_id() != m.upstream_id()
        {
            return Err(CallError::Authentication);
        }
        let mut body = json!({"model":m.upstream_id(),"stream":r.streaming});
        if r.schema.is_some() && !m.capabilities().structured_output {
            return Err(CallError::Unsupported);
        }
        if let Some(t) = r.generation.temperature {
            if !m.capabilities().temperature {
                return Err(CallError::Unsupported);
            }
            body["temperature"] = json!(t);
        }
        let mut headers = json!({});
        if m.id().provider() == "openai" && m.id().endpoint() == "coding-responses" {
            headers = json!({"originator":"loushang","OpenAI-Beta":"responses=experimental"});
        }
        let mut messages = vec![];
        let mut tools = vec![];
        for message in &r.context.messages {
            let Message::User(text) = message else {
                return Err(CallError::Unsupported);
            };
            messages.push(json!({"role":"user","content":text}));
        }
        for t in &r.context.tools {
            let f = json!({"name":t.name,"description":t.description,"parameters":t.parameters});
            tools.push(match m.protocol(){
                Protocol::OpenAiCompletions=>json!({"type":"function","function":f}),
                Protocol::OpenAiResponses=>json!({"type":"function","name":t.name,"description":t.description,"parameters":t.parameters}),
                Protocol::AnthropicMessages=>json!({"name":t.name,"description":t.description,"input_schema":t.parameters}),
            });
        }
        if !tools.is_empty() {
            body["tools"] = json!(tools);
        }
        match m.protocol() {
            Protocol::OpenAiCompletions => {
                if let Some(sys) = &r.context.system {
                    messages.insert(0, json!({"role":"system","content":sys}));
                }
                body["messages"] = json!(messages);
                if let Some(schema) = r.schema {
                    body["response_format"] = json!({"type":"json_schema","json_schema":{"name":"answer","schema":schema}});
                }
            }
            Protocol::OpenAiResponses => {
                if let Some(sys) = &r.context.system {
                    body["instructions"] = json!(sys);
                }
                body["input"] = json!(messages);
                if let Some(schema) = r.schema {
                    body["text"] =
                        json!({"format":{"type":"json_schema","name":"answer","schema":schema}});
                }
            }
            Protocol::AnthropicMessages => {
                headers["anthropic-version"] = json!("2023-06-01");
                if let Some(sys) = &r.context.system {
                    body["system"] = json!(sys);
                }
                for msg in &mut messages {
                    msg["content"] = json!([{"type":"text","text":msg["content"]}]);
                }
                body["messages"] = json!(messages);
                body["max_tokens"] = json!(4096);
            }
        }
        Ok(json!({"body":body,"headers":headers}))
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        let _credential = (&self.secret, self.bearer);
        Err(CallError::Unsupported)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bound_credential_is_private() {
        let c = Catalog::builtin().unwrap();
        let m = c.resolve("deepseek:deepseek-v4-pro").unwrap();
        let a = HttpAdapter::api_key(m, "fictional").unwrap();
        assert!(a.secret == "fictional" && !a.bearer);
        assert_eq!(a.model.id(), m.id());
    }
}
