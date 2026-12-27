//! Protocol-independent SSE checks and routing. Terminal markers belong to each adapter.
use super::*;
mod messages;

fn payload(frame: &sse::Frame) -> Result<Value> {
    let v: Value = crate::ai::response_json::envelope(frame.data.as_bytes())?;
    if let Some(name) = frame.name.as_deref()
        && v["type"] != name
    {
        return Err(Invalid);
    }
    if !v["error"].is_null() || !v["refusal"].is_null() {
        return Err(Invalid);
    }
    Ok(v)
}

impl Decoder<'_> {
    pub async fn event(&mut self, frame: &sse::Frame) -> Result<bool> {
        match self.api {
            Chat => self.chat_frame(frame).await,
            Responses => self.response_event(&payload(frame)?).await,
            Anthropic => self.message_frame(&payload(frame)?).await,
        }
    }

    async fn chat_frame(&mut self, frame: &sse::Frame) -> Result<bool> {
        if frame.name.is_some() {
            return Err(Invalid);
        }
        if frame.data.trim() == "[DONE]" {
            self.end().await?;
            return Ok(true);
        }
        self.chat(&payload(frame)?, true).await?;
        Ok(false)
    }
}
