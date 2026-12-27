use super::Plan;
use loushang::ai::*;
use serde_json::{Value, json};

pub(super) struct Inventory(pub Plan);

#[async_trait::async_trait]
impl Adapter for Inventory {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let items: Vec<_> = request
            .context
            .messages
            .iter()
            .filter_map(|m| match m {
                Message::Tool { content, .. } => Some(content.as_str()),
                _ => None,
            })
            .collect();
        match items.len() {
            0 => Ok(Value::Null),
            3 => Ok(json!(items.join("，"))),
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, request: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(answer) = request.as_str() {
            out.emit(Part::Text(answer.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let ids: &[&str] = match self.0 {
            Plan::Replay(id) => &["fresh", id],
            _ => &["paper", "ink", "pen"],
        };
        for (index, id) in (0u32..).zip(ids) {
            out.emit(Part::ToolStart {
                index,
                id: (*id).into(),
                name: "stock".into(),
            })
            .await?;
            let bin = if matches!(self.0, Plan::Replay(_)) {
                9
            } else {
                index
            };
            out.emit(Part::Arguments {
                index,
                fragment: json!({"bin":bin}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
