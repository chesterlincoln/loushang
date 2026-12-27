//! Common block validation for streamed and complete Messages responses.
use super::*;

fn string_field<'a>(block: &'a Value, key: &str) -> Result<&'a str> {
    fields(block, &["type", key])?;
    string(&block[key])
}

fn thinking(b: &Value) -> Result<&str> {
    fields(b, &["type", "thinking", "signature"])?;
    if !b["signature"].is_null() {
        string(&b["signature"])?;
    }
    string(&b["thinking"])
}

impl Decoder<'_> {
    pub(super) async fn anthropic_block(&mut self, i: u32, b: &Value, stream: bool) -> Result {
        match string(&b["type"])? {
            "text" => self.emit_text(string_field(b, "text")?, false).await,
            "thinking" => self.emit_text(thinking(b)?, true).await,
            "redacted_thinking" => string_field(b, "data").map(|_| ()),
            "tool_use" => self.message_tool(i, b, stream).await,
            _ => Err(Invalid),
        }
    }

    async fn message_tool(&mut self, i: u32, b: &Value, stream: bool) -> Result {
        fields(b, &["type", "id", "name", "input"])?;
        let input = b["input"].as_object().ok_or(Invalid)?;
        self.tool(i, &b["id"], &b["name"]).await?;
        if !stream || !input.is_empty() {
            self.arguments(i, &b["input"].to_string()).await?;
            self.sealed.insert(i);
        }
        Ok(())
    }

    pub(super) async fn full_message(&mut self, v: &Value) -> Result {
        messages_header(v, false)?;
        for (n, b) in list(&v["content"])?.iter().enumerate() {
            self.anthropic_block(n as u32, b, false).await?;
        }
        self.stop = Some(stop(Anthropic, &v["stop_reason"])?);
        self.usage(&v["usage"]).await
    }
}
