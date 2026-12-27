use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Default, Clone, Copy)]
pub enum Reviewer {
    #[default]
    Normal,
    TryWrite,
    TextOnly,
}

pub(super) struct Offline(pub Arc<AtomicUsize>, pub Reviewer);

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let context = request.context;
        let [tool] = context.tools.as_slice() else {
            return Err(CallError::InvalidInput);
        };
        match (context.messages.last(), self.1) {
            (Some(Message::Tool { .. }), _) | (Some(Message::User(_)), Reviewer::TextOnly) => {
                Ok(json!(format!("{} 私有说明", tool.name)))
            }
            (Some(Message::User(_)), mode) => {
                let name = match mode {
                    Reviewer::TryWrite => "save",
                    _ => &tool.name,
                };
                Ok(json!([name, format!("op{}", context.messages.len())]))
            }
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, value: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        if let Some(text) = value.as_str() {
            out.emit(Part::Text(text.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: value[1].as_str().ok_or(CallError::InvalidInput)?.into(),
            name: value[0].as_str().ok_or(CallError::InvalidInput)?.into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: "{}".into(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
