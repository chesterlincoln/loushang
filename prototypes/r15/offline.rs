use crate::device::ZONES;
use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub(crate) struct ModelStub(pub AtomicUsize);

#[async_trait::async_trait]
impl Adapter for ModelStub {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let messages = &r.context.messages;
        if messages.len() == 1 {
            return Ok(Value::Null);
        }
        let results: Vec<_> = messages
            .iter()
            .skip(1)
            .filter_map(|m| match m {
                Message::Tool { content, .. } if !content.ends_with("已受理") => {
                    Some(content.as_str())
                }
                Message::User(text) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        Ok(if results.is_empty() {
            json!("盘点中")
        } else {
            json!(results.join("，"))
        })
    }
    async fn send(&self, request: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        if let Some(answer) = request.as_str() {
            out.emit(Part::Text(answer.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        for (index, zone) in (0u32..).zip(ZONES) {
            out.emit(Part::ToolStart {
                index,
                id: zone.id().into(),
                name: "scan".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: json!({"zone":zone.id()}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
