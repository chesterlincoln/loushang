mod chat;
mod control;
mod messages;
mod responses;
mod stream;
mod usage;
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
    counts: usage::InputCounts,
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
            counts: usage::InputCounts::default(),
        }
    }
    async fn text(&self, v: &Value, reasoning: bool) -> Result {
        if v.is_null() {
            return Ok(());
        }
        self.emit_text(string(v)?, reasoning).await
    }
    async fn emit_text(&self, text: &str, reasoning: bool) -> Result {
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
    pub async fn full(&mut self, v: Value) -> Result {
        if !v["error"].is_null() || !v["refusal"].is_null() {
            return Err(Invalid);
        }
        match self.api {
            Chat => self.chat(&v, false).await?,
            Responses => self.response_snapshot(&v, None).await?,
            Anthropic => self.full_message(&v).await?,
        }
        self.end().await
    }
    async fn end(&mut self) -> Result {
        self.out
            .emit(Part::End(self.stop.take().ok_or(Invalid)?))
            .await
    }
}
