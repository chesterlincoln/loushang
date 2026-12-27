//! A Chat event has one choice or a usage-only trailer.
use super::*;

fn message(choice: &Value, stream: bool) -> Result<&Value> {
    let field = if stream { "delta" } else { "message" };
    fields(choice, &["index", field, "finish_reason"])?;
    let body = &choice[field];
    fields(
        body,
        &["role", "content", "tool_calls", "reasoning_content"],
    )?;
    check_message(body)?;
    if choice.get("index").is_some_and(|i| i.as_u64() != Some(0)) {
        return Err(Invalid);
    }
    Ok(body)
}

fn position(tool: &Value, ordinal: usize, stream: bool) -> Result<u32> {
    let i = if stream {
        index(&tool["index"])?
    } else {
        ordinal as u32
    };
    fields(tool, &["index", "id", "type", "function"])?;
    fields(&tool["function"], &["name", "arguments"])?;
    if (!stream
        && tool
            .get("index")
            .is_some_and(|v| v.as_u64() != Some(i as u64)))
        || tool.get("type").is_some_and(|kind| kind != "function")
    {
        return Err(Invalid);
    }
    Ok(i)
}

impl Decoder<'_> {
    fn chat_header(&mut self, v: &Value) -> Result {
        fields(v, &["id", "choices", "usage"])?;
        if let Some(id) = response_id(v)? {
            if self.chat_id.as_deref().is_some_and(|old| old != id) {
                return Err(Invalid);
            }
            self.chat_id.get_or_insert_with(|| id.to_owned());
        }
        Ok(())
    }

    pub(super) async fn chat(&mut self, v: &Value, stream: bool) -> Result {
        self.chat_header(v)?;
        match list(&v["choices"])? {
            [choice] if self.stop.is_none() => self.choice(choice, stream).await?,
            [] if stream && !v["usage"].is_null() => {}
            _ => return Err(Invalid),
        }
        self.usage(&v["usage"]).await
    }

    async fn choice(&mut self, choice: &Value, stream: bool) -> Result {
        let body = message(choice, stream)?;
        self.text(&body["reasoning_content"], true).await?;
        self.text(&body["content"], false).await?;
        self.chat_tools(&body["tool_calls"], stream).await?;
        if !choice["finish_reason"].is_null() {
            self.stop = Some(stop(Chat, &choice["finish_reason"])?);
        }
        Ok(())
    }

    async fn chat_tools(&mut self, tools: &Value, stream: bool) -> Result {
        if tools.is_null() {
            return Ok(());
        }
        for (ordinal, tool) in list(tools)?.iter().enumerate() {
            let i = position(tool, ordinal, stream)?;
            self.chat_tool(i, tool).await?;
        }
        Ok(())
    }

    async fn chat_tool(&mut self, i: u32, tool: &Value) -> Result {
        let f = &tool["function"];
        if !self.tools.contains(&i) || self.sealed.contains(&i) {
            self.tool(i, &tool["id"], &f["name"]).await?;
        } else if !tool["id"].is_null() || !f["name"].is_null() {
            return Err(Invalid);
        }
        // Identity is visible even when the following fragment is malformed.
        if !f["arguments"].is_null() {
            self.arguments(i, string(&f["arguments"])?).await?;
        }
        Ok(())
    }
}
