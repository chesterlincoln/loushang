use super::*;
use crate::ai::Modality;
use CallError::{InvalidInput as Invalid, Unsupported};
use std::collections::{HashMap, HashSet};

pub(super) struct Checks {
    pub tools: HashMap<String, jsonschema::Validator>,
    pub output: Option<jsonschema::Validator>,
    pub repairs: usize,
}

fn name(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

pub(super) fn options(
    model: &Model,
    ctx: &mut Context,
    opts: &CallOptions,
    streaming: bool,
    schema: Option<&Value>,
) -> Result<Checks, CallError> {
    let caps = model.capabilities();
    let g = &opts.generation;
    if !(1..=3).contains(&opts.max_attempts)
        || [opts.timeout, opts.idle_timeout]
            .iter()
            .any(|t| t.is_zero() || *t > Duration::from_secs(86400))
        || g.temperature.is_some_and(|t| !(0.0..=2.0).contains(&t))
        || g.max_output_tokens
            .is_some_and(|n| n == 0 || n > caps.max_tokens.unwrap_or(caps.context_window))
        || g.cache_key.as_ref().is_some_and(|k| k.trim().is_empty())
        || ctx.tools.len() > 128
        || ctx.messages.is_empty()
    {
        return Err(Invalid);
    }
    if (streaming && !caps.stream)
        || (schema.is_some() && !caps.structured_output)
        || (g.temperature.is_some() && !caps.temperature)
        || (!ctx.tools.is_empty() && !caps.tool_use)
        || match &g.reasoning {
            Reasoning::Default => false,
            Reasoning::Disabled => caps.reasoning_required,
            Reasoning::Enabled => !caps.reasoning,
            Reasoning::Effort(e) => {
                !caps.reasoning_efforts.contains(e) || (e == "none" && caps.reasoning_required)
            }
        }
    {
        return Err(Unsupported);
    }
    let mut tools = HashMap::new();
    for t in &ctx.tools {
        if !name(&t.name) || t.parameters["type"] != "object" || tools.contains_key(&t.name) {
            return Err(Invalid);
        }
        tools.insert(t.name.clone(), validator(&t.parameters)?);
    }
    match &g.tool_choice {
        ToolChoice::Named(n) if !tools.contains_key(n) => return Err(Invalid),
        ToolChoice::Required if tools.is_empty() => return Err(Invalid),
        _ => {}
    }
    let output = schema.map(validator).transpose()?;
    for m in &ctx.messages {
        match m {
            Message::User(s) if s.is_empty() => return Err(Invalid),
            Message::User(_) if !caps.input.contains(&Modality::Text) => return Err(Unsupported),
            Message::UserContent(parts) => {
                if parts.is_empty() {
                    return Err(Invalid);
                }
                for item in parts {
                    match item {
                        Content::Text(text) if text.is_empty() => return Err(Invalid),
                        Content::Text(_) if !caps.input.contains(&Modality::Text) => {
                            return Err(Unsupported);
                        }
                        Content::Image { .. } if !caps.input.contains(&Modality::Image) => {
                            return Err(Unsupported);
                        }
                        Content::Attachment { .. } if !caps.attachment => return Err(Unsupported),
                        Content::Image { media_type, bytes }
                        | Content::Attachment { media_type, bytes } => {
                            if bytes.is_empty()
                                || media_type.is_empty()
                                || media_type.chars().any(char::is_control)
                            {
                                return Err(Invalid);
                            }
                            if bytes.len() > 8 * 1024 * 1024 {
                                return Err(CallError::Limit);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let repairs = pair(ctx, opts.pairing)?;
    // Pairing may rewrite a tool batch. Only the final message can be compared.
    for message in &mut ctx.messages {
        if let Message::Assistant(reply) = message {
            reply.restrict_reasoning(model);
        }
    }
    Ok(Checks {
        tools,
        output,
        repairs,
    })
}

fn validator(schema: &Value) -> Result<jsonschema::Validator, CallError> {
    jsonschema::validator_for(schema).map_err(|_| Invalid)
}

/// Only consecutive results belong to an assistant message. Never synthesize a result.
fn pair(ctx: &mut Context, mode: Pairing) -> Result<usize, CallError> {
    let mut messages = std::mem::take(&mut ctx.messages).into_iter().peekable();
    let mut calls = HashSet::new();
    let mut results = HashSet::new();
    let mut repairs = 0;
    while let Some(message) = messages.next() {
        match message {
            Message::Assistant(mut reply) => {
                if (reply.stop == Stop::ToolUse) == reply.calls.is_empty() {
                    return Err(Invalid);
                }
                let mut pending = HashSet::new();
                for c in &reply.calls {
                    if c.id.trim().is_empty()
                        || !calls.insert(c.id.clone())
                        || !name(&c.name)
                        || !c.arguments.is_object()
                    {
                        return Err(Invalid);
                    }
                    pending.insert(c.id.clone());
                }
                let mut matched = vec![];
                while let Some(Message::Tool { id, .. }) = messages.peek() {
                    if !results.insert(id.clone()) {
                        return Err(Invalid);
                    }
                    let valid = pending.remove(id);
                    let item = messages.next().ok_or(Invalid)?;
                    if valid {
                        matched.push(item);
                    } else {
                        repairs += 1;
                    }
                }
                repairs += pending.len();
                reply.calls.retain(|c| !pending.contains(&c.id));
                if reply.stop == Stop::ToolUse && reply.calls.is_empty() {
                    if reply.text.is_empty() && reply.images.is_empty() {
                        continue;
                    }
                    reply.stop = Stop::Complete;
                }
                ctx.messages.push(Message::Assistant(reply));
                ctx.messages.extend(matched);
            }
            Message::Tool { id, .. } => {
                if !results.insert(id) {
                    return Err(Invalid);
                }
                repairs += 1;
            }
            other => ctx.messages.push(other),
        }
    }
    if ctx.messages.is_empty() || (repairs > 0 && mode == Pairing::Strict) {
        return Err(Invalid);
    }
    Ok(repairs)
}
