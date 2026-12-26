mod responses;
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
fn stop(api: Protocol, v: &Value) -> Result<Stop> {
    match (api, string(v)?) {
        (Chat, "stop") | (Anthropic, "end_turn" | "stop_sequence") => Ok(Stop::Complete),
        (Chat, "length") | (Anthropic, "max_tokens") => Ok(Stop::Length),
        (Chat, "tool_calls") | (Anthropic, "tool_use") => Ok(Stop::ToolUse),
        _ => Err(Invalid),
    }
}

// Validate known protocol structures, never arbitrary tool input keys.
fn fields(v: &Value, allowed: &[&str]) -> Result {
    const STRUCTURES: &[&str] = &[
        "id",
        "role",
        "index",
        "name",
        "type",
        "text",
        "thinking",
        "signature",
        "data",
        "arguments",
        "reasoning_content",
        "stop_sequence",
        "message",
        "content_block",
        "delta",
        "choices",
        "content",
        "tool_calls",
        "function_call",
        "function",
        "stop_reason",
        "finish_reason",
        "partial_json",
        "input",
        "usage",
        "prompt_tokens",
        "completion_tokens",
        "input_tokens",
        "output_tokens",
        "total_tokens",
        "prompt_cache_hit_tokens",
        "cache_read_input_tokens",
        "cache_creation_input_tokens",
        "prompt_tokens_details",
        "completion_tokens_details",
        "input_tokens_details",
        "output_tokens_details",
        "cache_creation",
        "ephemeral_5m_input_tokens",
        "ephemeral_1h_input_tokens",
        "cached_tokens",
        "reasoning_tokens",
    ];
    if v["type"] == "error"
        || !v.is_object()
        || !v["error"].is_null()
        || !v["refusal"].is_null()
        || STRUCTURES
            .iter()
            .any(|key| !v[*key].is_null() && !allowed.contains(key))
    {
        return Err(Invalid);
    }
    Ok(())
}

fn check_message(v: &Value) -> Result {
    if v.get("role").is_some_and(|role| role != "assistant") {
        return Err(Invalid);
    }
    Ok(())
}

fn response_id(v: &Value) -> Result<Option<&str>> {
    v.get("id")
        .map(|v| {
            let id = string(v)?;
            if id.trim().is_empty() || id.chars().any(char::is_control) {
                return Err(Invalid);
            }
            Ok(id)
        })
        .transpose()
}

fn check_sequence(v: &Value) -> Result {
    if !v["stop_sequence"].is_null()
        && (v["stop_reason"] != "stop_sequence" || !v["stop_sequence"].is_string())
    {
        return Err(Invalid);
    }
    Ok(())
}

fn messages_header(v: &Value, stream: bool) -> Result {
    fields(
        v,
        &[
            "id",
            "role",
            "type",
            "content",
            "stop_reason",
            "stop_sequence",
            "usage",
        ],
    )?;
    check_message(v)?;
    check_sequence(v)?;
    response_id(v)?;
    if v.get("type").is_some_and(|kind| kind != "message")
        || (stream
            && (!v["stop_reason"].is_null()
                || v.get("content")
                    .is_some_and(|body| !body.as_array().is_some_and(Vec::is_empty))))
    {
        return Err(Invalid);
    }
    Ok(())
}

pub(super) struct Decoder<'a> {
    responses: responses::State,
    chat_id: Option<String>,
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
            responses: responses::State::default(),
            chat_id: None,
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
        let mut u = Usage::default();
        // Keep updates local until the entire usage block has been accepted.
        let mut next_gross = self.gross;
        let mut next_cached = self.cached;
        match self.api {
            Anthropic => {
                fields(
                    v,
                    &[
                        "input_tokens",
                        "output_tokens",
                        "cache_read_input_tokens",
                        "cache_creation_input_tokens",
                        "cache_creation",
                    ],
                )?;
                let cache = &v["cache_creation"];
                if !cache.is_null() {
                    let bins = ["ephemeral_5m_input_tokens", "ephemeral_1h_input_tokens"];
                    fields(cache, &bins)?;
                    for bin in bins {
                        count(&cache[bin])?;
                    }
                }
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
                fields(
                    v,
                    &[
                        input,
                        output,
                        details,
                        out_details,
                        "total_tokens",
                        "prompt_cache_hit_tokens",
                    ],
                )?;
                for (key, counter) in [
                    (details, "cached_tokens"),
                    (out_details, "reasoning_tokens"),
                ] {
                    if !v[key].is_null() {
                        fields(&v[key], &[counter])?;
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
        fields(v, &["id", "choices", "usage"])?;
        if let Some(id) = response_id(v)? {
            if self.chat_id.as_deref().is_some_and(|old| old != id) {
                return Err(Invalid);
            }
            self.chat_id.get_or_insert_with(|| id.to_owned());
        }
        let choices = list(&v["choices"])?;
        if choices.len() > 1 {
            return Err(Invalid);
        }
        if let Some(c) = choices.first() {
            if self.stop.is_some() {
                return Err(Invalid);
            }
            let field = if stream { "delta" } else { "message" };
            fields(c, &["index", field, "finish_reason"])?;
            let msg = &c[field];
            fields(msg, &["role", "content", "tool_calls", "reasoning_content"])?;
            check_message(msg)?;
            if c.get("index").is_some_and(|i| i.as_u64() != Some(0)) {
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
                    fields(t, &["index", "id", "type", "function"])?;
                    fields(f, &["name", "arguments"])?;
                    if (!stream && t.get("index").is_some_and(|v| v.as_u64() != Some(i as u64)))
                        || t.get("type").is_some_and(|kind| kind != "function")
                    {
                        return Err(Invalid);
                    }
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
                self.stop = Some(stop(Chat, &c["finish_reason"])?);
            }
        } else if !stream || v["usage"].is_null() {
            return Err(Invalid);
        }
        self.usage(&v["usage"]).await
    }

    async fn anthropic_block(&mut self, i: u32, b: &Value, stream: bool) -> Result {
        let kind = string(&b["type"])?;
        fields(
            b,
            match kind {
                "text" => &["type", "text"],
                "thinking" => &["type", "thinking", "signature"],
                "redacted_thinking" => &["type", "data"],
                "tool_use" => &["type", "id", "name", "input"],
                _ => return Err(Invalid),
            },
        )?;
        if !b["signature"].is_null() && !b["signature"].is_string() {
            return Err(Invalid);
        }

        match kind {
            "text" if b["text"].is_string() => self.text(&b["text"], false).await,
            "thinking" if b["thinking"].is_string() => self.text(&b["thinking"], true).await,
            "redacted_thinking" if b["data"].is_string() => Ok(()),
            "tool_use" => {
                let input = b["input"].as_object().ok_or(Invalid)?;
                self.tool(i, &b["id"], &b["name"]).await?;
                if !stream || !input.is_empty() {
                    self.arguments(i, &b["input"].to_string()).await?;
                    self.sealed.insert(i);
                }
                Ok(())
            }
            _ => Err(Invalid),
        }
    }

    pub async fn full(&mut self, v: Value) -> Result {
        if !v["error"].is_null() || !v["refusal"].is_null() {
            return Err(Invalid);
        }
        match self.api {
            Chat => self.chat(&v, false).await?,
            Responses => self.response_snapshot(&v, None).await?,
            Anthropic => {
                messages_header(&v, false)?;
                for (n, b) in list(&v["content"])?.iter().enumerate() {
                    self.anthropic_block(n as u32, b, false).await?;
                }
                self.stop = Some(stop(Anthropic, &v["stop_reason"])?);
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

    pub async fn event(&mut self, frame: &sse::Frame) -> Result<bool> {
        if self.api == Chat && frame.name.is_some() {
            return Err(Invalid);
        }
        let data = &frame.data;
        if self.api == Chat && data.trim() == "[DONE]" {
            self.end().await?;
            return Ok(true);
        }
        let v: Value = crate::ai::response_json::envelope(data.as_bytes())?;
        if let Some(name) = frame.name.as_deref()
            && v["type"] != name
        {
            return Err(Invalid);
        }
        if !v["error"].is_null() || !v["refusal"].is_null() {
            return Err(Invalid);
        }
        match self.api {
            Chat => self.chat(&v, true).await?,
            Responses => return self.response_event(&v).await,
            Anthropic => {
                let event = string(&v["type"])?;
                fields(
                    &v,
                    match event {
                        "message_start" => &["type", "message"],
                        "content_block_start" => &["type", "index", "content_block"],
                        "content_block_delta" => &["type", "index", "delta"],
                        "content_block_stop" => &["type", "index"],
                        "message_delta" => &["type", "delta", "usage"],
                        _ => &["type"],
                    },
                )?;
                match event {
                    "ping" => {}
                    "message_start" if !self.started => {
                        messages_header(&v["message"], true)?;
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
                        let variant = string(&d["type"])?;
                        fields(
                            d,
                            match variant {
                                "text_delta" => &["type", "text"],
                                "thinking_delta" => &["type", "thinking"],
                                "signature_delta" => &["type", "signature"],
                                "input_json_delta" => &["type", "partial_json"],
                                _ => return Err(Invalid),
                            },
                        )?;
                        match (kind, variant) {
                            ("thinking", "thinking_delta") if d["thinking"].is_string() => {
                                self.text(&d["thinking"], true).await?
                            }
                            ("text", "text_delta") if d["text"].is_string() => {
                                self.text(&d["text"], false).await?
                            }
                            ("tool_use", "input_json_delta") => {
                                self.arguments(i, string(&d["partial_json"])?).await?
                            }
                            ("thinking", "signature_delta") if d["signature"].is_string() => {}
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
                        fields(&v["delta"], &["stop_reason", "stop_sequence"])?;
                        check_sequence(&v["delta"])?;
                        self.stop = Some(stop(Anthropic, &v["delta"]["stop_reason"])?);
                        self.usage(&v["usage"]).await?;
                    }
                    "message_stop" if self.started && self.blocks.is_empty() => {
                        self.end().await?;
                        return Ok(true);
                    }
                    _ => return Err(Invalid),
                }
            }
        }
        Ok(false)
    }
}
