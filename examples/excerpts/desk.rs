//! A trusted offline host for exercising historical excerpts. All data are synthetic.
use loushang::{
    agent::Failure,
    ai::{self, CallError, Message, Part},
    harness::{Entry, governance::*},
};
use serde_json::Value;
use std::sync::{Arc, Mutex};

pub struct Desk;
#[async_trait::async_trait]
impl Product for Desk {
    fn revision(&self) -> String {
        "notes.v1".into()
    }
    fn instructions(&self) -> String {
        "Only use confirmed answers.".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "not supported".into(),
            failed: true,
        })
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}
#[async_trait::async_trait]
impl Interaction for Desk {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
}

#[derive(Default, Clone)]
pub struct Offline(Arc<Mutex<Vec<Vec<Message>>>>);
impl Offline {
    pub fn requests(&self) -> Result<Vec<Vec<Message>>, CallError> {
        self.0
            .lock()
            .map(|log| log.clone())
            .map_err(|_| CallError::InvalidInput)
    }
}

#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, req: ai::Request<'_>) -> Result<Value, CallError> {
        self.0
            .lock()
            .map_err(|_| CallError::InvalidInput)?
            .push(req.context.messages.clone());
        Ok(Value::String("ready".into()))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        if body != "ready" {
            return Err(CallError::InvalidInput);
        }
        out.emit(Part::Text("收到".into())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}
