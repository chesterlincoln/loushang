use super::Event;
use loushang::ai::{Adapter, CallError, Message, Output, Part, Request, Stop};
use serde_json::{Value, json};
use std::sync::Arc;
#[derive(Clone)]
pub(super) struct Sink {
    pub save: super::Save,
    pub failed: bool,
    pub retired: loushang::ai::Cancellation,
    pub profile: &'static str,
    pub observe: Arc<dyn Fn(Event<'_>) + Send + Sync>,
}
#[async_trait::async_trait]
impl Adapter for Sink {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        request
            .context
            .messages
            .iter()
            .map(|m| match m {
                Message::User(text) => Ok(json!(["user", text])),
                Message::Assistant(reply) => Ok(json!(["assistant", reply.text])),
                _ => Err(CallError::InvalidInput),
            })
            .collect()
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        (self.observe)(Event::Sent(body));
        let last = body
            .as_array()
            .and_then(|messages| messages.last())
            .ok_or(CallError::InvalidInput)?;
        if last[0] != "user" {
            return Err(CallError::InvalidInput);
        }
        let text = last[1].as_str().ok_or(CallError::InvalidInput)?;
        out.emit(Part::Text(format!("{}·{}", self.profile, text)))
            .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
