use super::*;
use Protocol::{
    AnthropicMessages as Anthropic, OpenAiCompletions as Chat, OpenAiResponses as Responses,
};
use std::collections::{BTreeMap, BTreeSet};

type Result<T = ()> = std::result::Result<T, CallError>;
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or(Invalid)
}
fn list(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or(Invalid)
}
fn index(v: &Value) -> Result<u32> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(Invalid)
}
fn stop(v: &Value) -> Result<Stop> {
    match string(v)? {
        "stop" | "end_turn" | "stop_sequence" => Ok(Stop::Complete),
        "length" | "max_tokens" => Ok(Stop::Length),
        "tool_calls" | "tool_use" => Ok(Stop::ToolUse),
        _ => Err(Invalid),
    }
}

pub(super) struct Decoder<'a> {
    api: Protocol,
    out: &'a Output,
    stop: Option<Stop>,
    tools: BTreeSet<u32>,
    fragments: BTreeMap<u32, String>,
    sealed: BTreeSet<u32>,
    blocks: BTreeMap<u32, String>,
    seen_blocks: BTreeSet<u32>,
    started: bool,
    gross: Option<u64>,
    cached: Option<u64>,
}
impl<'a> Decoder<'a> {
    pub fn new(api: Protocol, out: &'a Output) -> Self {
        Self {
            api,
            out,
            stop: None,
            tools: BTreeSet::new(),
            fragments: BTreeMap::new(),
            sealed: BTreeSet::new(),
            blocks: BTreeMap::new(),
            seen_blocks: BTreeSet::new(),
            started: false,
            gross: None,
            cached: None,
        }
    }
    async fn text(&self, v: &Value, reasoning: bool) -> Result {
        if v.is_null() {
            return Ok(());
        }
        let text = string(v)?;
        if text.is_empty() {
            return Ok(());
        }
        self.out
            .emit(if reasoning {
                Part::Reasoning(text.into())
            } else {
                Part::Text(text.into())
            })
            .await
    }
    async fn tool(&mut self, i: u32, id: &Value, name: &Value) -> Result {
        if !self.tools.insert(i) {
            return Err(Invalid);
        }
        self.out
            .emit(Part::ToolStart {
                index: i,
                id: string(id)?.into(),
                name: string(name)?.into(),
            })
            .await
    }
    async fn arguments(&mut self, i: u32, s: &str) -> Result {
        if !self.tools.contains(&i) || self.sealed.contains(&i) {
            return Err(Invalid);
        }
        if s.is_empty() {
            return Ok(());
        }
        let buf = self.fragments.entry(i).or_default();
        if buf.len() + s.len() > 256 * 1024 {
            return Err(CallError::Limit);
        }
        buf.push_str(s);
        self.out
            .emit(Part::Arguments {
                index: i,
                fragment: s.into(),
            })
            .await
    }
    async fn usage(&mut self, v: &Value) -> Result {
        fn count(v: &Value) -> Result<Option<u64>> {
            if v.is_null() {
                return Ok(None);
            }
            Ok(Some(v.as_u64().ok_or(Invalid)?))
        }
        if v.is_null() {
            return Ok(());
        }
        if !v.is_object() {
            return Err(Invalid);
        }
        let mut u = Usage::default();
        // Keep updates local until the entire usage block has been accepted.
        let mut next_gross = self.gross;
        let mut next_cached = self.cached;
        match self.api {
            Anthropic => {
                u.input = count(&v["input_tokens"])?;
                u.cache_read = count(&v["cache_read_input_tokens"])?;
                u.cache_write = count(&v["cache_creation_input_tokens"])?;
                u.output = count(&v["output_tokens"])?;
            }
            Chat | Responses => {
                let (input, output, details, out_details) = if self.api == Chat {
                    (
                        "prompt_tokens",
                        "completion_tokens",
                        "prompt_tokens_details",
                        "completion_tokens_details",
                    )
                } else {
                    (
                        "input_tokens",
                        "output_tokens",
                        "input_tokens_details",
                        "output_tokens_details",
                    )
                };
                for field in [details, out_details] {
                    if !v[field].is_null() && !v[field].is_object() {
                        return Err(Invalid);
                    }
                }
                let gross = count(&v[input])?;
                let detail = count(&v[details]["cached_tokens"])?;
                let hits = count(&v["prompt_cache_hit_tokens"])?;
                if let (Some(x), Some(y)) = (detail, hits)
                    && x != y
                {
                    return Err(Invalid);
                }
                let cached = detail.or(hits);
                if gross.is_some() || cached.is_some() {
                    next_gross = gross.or(self.gross);
                    next_cached = cached.or(self.cached);
                    u.cache_read = cached;
                    u.input = next_gross
                        .map(|n| n.checked_sub(next_cached.unwrap_or(0)).ok_or(Invalid))
                        .transpose()?;
                }
                u.output = count(&v[output])?;
                u.reasoning = count(&v[out_details]["reasoning_tokens"])?;
                u.total = count(&v["total_tokens"])?;
                if u != Usage::default() {
                    u.cache_write = Some(0);
                }
            }
        }
        if u == Usage::default() {
            return Ok(());
        }
        self.out.emit(Part::Usage(u)).await?;
        self.gross = next_gross;
        self.cached = next_cached;
        Ok(())
    }
    async fn chat(&mut self, v: &Value, stream: bool) -> Result {
        let choices = list(&v["choices"])?;
        if choices.len() > 1 {
            return Err(Invalid);
        }
        if let Some(c) = choices.first() {
            if self.stop.is_some() {
                return Err(Invalid);
            }
            let msg = &c[if stream { "delta" } else { "message" }];
            if !msg.is_object() || !msg["refusal"].is_null() {
                return Err(Invalid);
            }
            self.text(&msg["reasoning_content"], true).await?;
            self.text(&msg["content"], false).await?;
            if !msg["tool_calls"].is_null() {
                for (n, t) in list(&msg["tool_calls"])?.iter().enumerate() {
                    let i = if stream {
                        index(&t["index"])?
                    } else {
                        n as u32
                    };
                    let f = &t["function"];
                    if !self.tools.contains(&i) || self.sealed.contains(&i) {
                        self.tool(i, &t["id"], &f["name"]).await?;
                    } else if !t["id"].is_null() || !f["name"].is_null() {
                        return Err(Invalid);
                    }
                    if !f["arguments"].is_null() {
                        self.arguments(i, string(&f["arguments"])?).await?;
                    }
                }
            }
            if !c["finish_reason"].is_null() {
                self.stop = Some(stop(&c["finish_reason"])?);
            }
        } else if !stream || v["usage"].is_null() {
            return Err(Invalid);
        }
        self.usage(&v["usage"]).await
    }

    async fn response_end(&mut self, v: &Value, stream: bool) -> Result {
        let status = string(&v["status"])?;
        if !stream {
            for (n, item) in list(&v["output"])?.iter().enumerate() {
                match string(&item["type"])? {
                    "message" => {
                        for block in list(&item["content"])? {
                            if block["type"] != "output_text" {
                                return Err(Invalid);
                            }
                            self.text(&block["text"], false).await?;
                        }
                    }
                    "function_call" => {
                        self.tool(n as u32, &item["call_id"], &item["name"]).await?;
                        self.arguments(n as u32, string(&item["arguments"])?)
                            .await?;
                    }
                    "reasoning" => {
                        for kind in ["summary", "content"] {
                            if let Some(items) = item[kind].as_array() {
                                for block in items {
                                    self.text(&block["text"], true).await?;
                                }
                            }
                        }
                    }
                    _ => return Err(Invalid),
                }
            }
        }
        self.stop = Some(match status {
            "completed" if self.tools.is_empty() => Stop::Complete,
            "completed" => Stop::ToolUse,
            "incomplete" if v["incomplete_details"]["reason"] == "max_output_tokens" => {
                Stop::Length
            }
            _ => return Err(Invalid),
        });
        self.usage(&v["usage"]).await
    }

    async fn anthropic_block(&mut self, i: u32, b: &Value, stream: bool) -> Result {
        match string(&b["type"])? {
            "text" => self.text(&b["text"], false).await,
            "thinking" => self.text(&b["thinking"], true).await,
            "redacted_thinking" => Ok(()),
            "tool_use" => {
                self.tool(i, &b["id"], &b["name"]).await?;
                if !stream || b["input"] != json!({}) {
                    if !b["input"].is_object() {
                        return Err(Invalid);
                    }
                    self.arguments(i, &b["input"].to_string()).await?;
                    self.sealed.insert(i);
                }
                Ok(())
            }
            _ => Err(Invalid),
        }
    }

    pub async fn full(&mut self, v: Value) -> Result {
        if !v["error"].is_null() {
            return Err(Invalid);
        }
        match self.api {
            Chat => self.chat(&v, false).await?,
            Responses => self.response_end(&v, false).await?,
            Anthropic => {
                for (n, b) in list(&v["content"])?.iter().enumerate() {
                    self.anthropic_block(n as u32, b, false).await?;
                }
                self.stop = Some(stop(&v["stop_reason"])?);
                self.usage(&v["usage"]).await?;
            }
        }
        self.end().await
    }
    async fn end(&mut self) -> Result {
        self.out
            .emit(Part::End(self.stop.take().ok_or(Invalid)?))
            .await
    }

    pub async fn event(&mut self, data: &str) -> Result<bool> {
        if self.api == Chat && data.trim() == "[DONE]" {
            self.end().await?;
            return Ok(true);
        }
        let v: Value = crate::ai::response_json::envelope(data.as_bytes())?;
        if !v["error"].is_null() {
            return Err(Invalid);
        }
        match self.api {
            Chat => self.chat(&v, true).await?,
            Responses => match string(&v["type"])? {
                "response.output_text.delta" => self.text(&v["delta"], false).await?,
                "response.reasoning_summary_text.delta" | "response.reasoning_text.delta" => {
                    self.text(&v["delta"], true).await?
                }
                "response.output_item.added" if v["item"]["type"] == "function_call" => {
                    let t = &v["item"];
                    self.tool(index(&v["output_index"])?, &t["call_id"], &t["name"])
                        .await?;
                }
                "response.function_call_arguments.delta" => {
                    self.arguments(index(&v["output_index"])?, string(&v["delta"])?)
                        .await?
                }
                "response.function_call_arguments.done" => {
                    let i = index(&v["output_index"])?;
                    let complete = string(&v["arguments"])?;
                    if let Some(parts) = self.fragments.get(&i) {
                        if parts != complete {
                            return Err(Invalid);
                        }
                    } else {
                        self.arguments(i, complete).await?;
                    }
                    if !self.sealed.insert(i) {
                        return Err(Invalid);
                    }
                }
                "response.completed" | "response.incomplete" => {
                    self.response_end(&v["response"], true).await?;
                    self.end().await?;
                    return Ok(true);
                }
                "response.failed" | "error" | "response.refusal.delta" => return Err(Invalid),
                _ => {}
            },
            Anthropic => match string(&v["type"])? {
                "ping" => {}
                "message_start" if !self.started => {
                    self.started = true;
                    self.usage(&v["message"]["usage"]).await?;
                }
                "content_block_start" if self.started && self.stop.is_none() => {
                    let i = index(&v["index"])?;
                    if !self.seen_blocks.insert(i) {
                        return Err(Invalid);
                    }
                    self.blocks
                        .insert(i, string(&v["content_block"]["type"])?.into());
                    self.anthropic_block(i, &v["content_block"], true).await?;
                }
                "content_block_delta" => {
                    let i = index(&v["index"])?;
                    let kind = self.blocks.get(&i).ok_or(Invalid)?.as_str();
                    let d = &v["delta"];
                    match (kind, string(&d["type"])?) {
                        ("thinking", "thinking_delta") => self.text(&d["thinking"], true).await?,
                        ("text", "text_delta") => self.text(&d["text"], false).await?,
                        ("tool_use", "input_json_delta") => {
                            self.arguments(i, string(&d["partial_json"])?).await?
                        }
                        ("thinking", "signature_delta") => {}
                        _ => return Err(Invalid),
                    }
                }
                "content_block_stop" => {
                    let i = index(&v["index"])?;
                    if self.blocks.remove(&i).is_none() {
                        return Err(Invalid);
                    }
                    if self.tools.contains(&i) && !self.fragments.contains_key(&i) {
                        self.arguments(i, "{}").await?;
                    }
                }
                "message_delta"
                    if self.started && self.blocks.is_empty() && self.stop.is_none() =>
                {
                    self.stop = Some(stop(&v["delta"]["stop_reason"])?);
                    self.usage(&v["usage"]).await?;
                }
                "message_stop" if self.started && self.blocks.is_empty() => {
                    self.end().await?;
                    return Ok(true);
                }
                _ => return Err(Invalid),
            },
        }
        Ok(false)
    }
}
