use super::*;
use CallError::Unsupported;
use Protocol::{
    AnthropicMessages as Anthropic, OpenAiCompletions as Chat, OpenAiResponses as Responses,
};
use base64::{Engine, engine::general_purpose::STANDARD};

pub(super) fn hint<'a>(m: &'a Model, key: &str) -> &'a Value {
    m.transport
        .as_ref()
        .and_then(|t| t.adapter.get(key))
        .unwrap_or(&Value::Null)
}

impl HttpAdapter {
    /// Check whether the built-in HTTP encoder can represent this strict request.
    ///
    /// Returns the reasoning control the encoder would write. ProviderDefault
    /// means no control is written, even if the catalog suggests a level.
    /// Pass the original Generation to the actual call.
    ///
    /// This compiles trusted schemas and encodes the full body synchronously.
    /// No credentials, authorization, HTTP headers or provider limits are checked.
    /// No adapter is invoked. Actual calls repeat the checks on their own input.
    pub fn preflight(r: Request<'_>) -> Result<ResolvedReasoning, CallError> {
        checked_body(r).map(|(_, control)| control)
    }
}

pub(super) fn checked_body(r: Request<'_>) -> Result<(Value, ResolvedReasoning), CallError> {
    r.preflight()?;
    let (body, control) = request_body(r)?;
    encode_body(&body)?;
    Ok((body, control))
}

fn request_body(r: Request<'_>) -> Result<(Value, ResolvedReasoning), CallError> {
    let model = r.model;
    let g = r.generation;
    let mut body = json!({"model":model.upstream_id(),"stream":r.streaming});
    generation(model, g, r.streaming, &mut body)?;
    messages(model, r.context, &mut body)?;
    if let Some(retention) = g.cache_retention {
        cache_retention(model, retention, &mut body)?;
    }
    let control = reasoning(model, &g.reasoning, &mut body)?;
    tools(
        model.protocol(),
        &r.context.tools,
        &g.tool_choice,
        &mut body,
    );
    if let Some(schema) = r.schema {
        output_schema(model, schema, r.streaming, &mut body)?;
    }
    Ok((body, control))
}

fn generation(
    model: &Model,
    g: &Generation,
    streaming: bool,
    body: &mut Value,
) -> Result<(), CallError> {
    if let Some(t) = g.temperature.or(model.defaults().temperature) {
        if !model.capabilities().temperature {
            return Err(Unsupported);
        }
        body["temperature"] = json!(t);
    }
    output_limit(model, g.max_output_tokens, body)?;
    response_options(model, streaming, body);
    if let Some(key) = &g.cache_key {
        if model.protocol() != Responses || hint(model, "promptCacheKey") == false {
            return Err(Unsupported);
        }
        body["prompt_cache_key"] = json!(key);
    }
    Ok(())
}

fn output_limit(model: &Model, requested: Option<u64>, body: &mut Value) -> Result<(), CallError> {
    let api = model.protocol();
    if let Some(n) = requested.or(model.defaults().max_output_tokens) {
        match api {
            Responses if hint(model, "maxOutputTokens") == false => {
                if requested.is_some() {
                    return Err(Unsupported);
                }
            }
            Responses => body["max_output_tokens"] = json!(n),
            Chat => {
                body[hint(model, "maxOutputTokensField")
                    .as_str()
                    .unwrap_or("max_tokens")] = json!(n)
            }
            Anthropic => body["max_tokens"] = json!(n),
        }
    } else if api == Anthropic {
        let cap = model.capabilities();
        body["max_tokens"] = json!(cap.max_tokens.unwrap_or(cap.context_window).min(4096));
    }
    Ok(())
}

fn response_options(model: &Model, streaming: bool, body: &mut Value) {
    let api = model.protocol();
    if api == Chat && streaming && hint(model, "streamingUsage") == true {
        body["stream_options"] = json!({"include_usage":true});
    }
    if api == Responses || (api == Chat && hint(model, "store") == false) {
        body["store"] = json!(false);
    }
}

fn cache_retention(
    model: &Model,
    retention: CacheRetention,
    body: &mut Value,
) -> Result<(), CallError> {
    let long = retention == CacheRetention::Long;
    if long && hint(model, "longCacheRetention") == false {
        return Err(Unsupported);
    }
    match model.protocol() {
        Responses => body["prompt_cache_retention"] = json!(if long { "24h" } else { "in-memory" }),
        Anthropic => {
            let block = body["messages"]
                .as_array_mut()
                .and_then(|v| v.last_mut())
                .and_then(|last| last["content"].as_array_mut())
                .and_then(|v| v.last_mut())
                .ok_or(Unsupported)?;
            block["cache_control"] = json!({"type":"ephemeral","ttl":if long{"1h"}else{"5m"}});
        }
        Chat => return Err(Unsupported),
    }
    Ok(())
}

fn output_schema(
    model: &Model,
    schema: &Value,
    streaming: bool,
    body: &mut Value,
) -> Result<(), CallError> {
    match model.protocol() {
        Chat if hint(model, "strictSchema") == false => {
            body["response_format"] = json!({"type":"json_object"});
            let prompt = format!("Return JSON satisfying this schema: {schema}");
            body["messages"]
                .as_array_mut()
                .ok_or(Invalid)?
                .insert(0, json!({"role":"system","content":prompt}));
        }
        Chat => {
            body["response_format"] = json!({"type":"json_schema","json_schema":{"name":"answer","schema":schema,"strict":true}})
        }
        Responses => {
            body["text"] = json!({"format":{"type":"json_schema","name":"answer","schema":schema,"strict":true}})
        }
        Anthropic if streaming => return Err(Unsupported),
        Anthropic => {
            body["output_config"]["format"] = json!({"type":"json_schema","schema":schema});
        }
    }
    Ok(())
}

fn reasoning(
    model: &Model,
    choice: &Reasoning,
    body: &mut Value,
) -> Result<ResolvedReasoning, CallError> {
    let control = model.resolve_reasoning(choice)?;
    if control == ResolvedReasoning::ProviderDefault {
        return Ok(control);
    }
    let explicit = *choice != Reasoning::Default;
    match model.protocol() {
        Chat => chat_reasoning(model, control, explicit, body),
        Responses => {
            let level = native_effort(model, &control)?;
            body["reasoning"] = json!({"effort":level});
            Ok(control)
        }
        Anthropic => Ok(messages_reasoning(model, control, explicit, body)),
    }
}

// A switch may be allowed even where no effort value can express it.
fn native_effort<'a>(model: &Model, control: &'a ResolvedReasoning) -> Result<&'a str, CallError> {
    match control {
        ResolvedReasoning::Enabled {
            effort: Some(level),
        } => Ok(level),
        ResolvedReasoning::Disabled
            if model
                .capabilities()
                .reasoning_efforts
                .iter()
                .any(|v| v == "none") =>
        {
            Ok("none")
        }
        _ => Err(Unsupported),
    }
}

fn chat_reasoning(
    model: &Model,
    control: ResolvedReasoning,
    explicit: bool,
    body: &mut Value,
) -> Result<ResolvedReasoning, CallError> {
    let switch = matches!(
        hint(model, "reasoningFormat").as_str(),
        Some("deepseek" | "moonshot")
    );
    if explicit && switch {
        let off = control == ResolvedReasoning::Disabled;
        body["thinking"] = json!({"type":if off {"disabled"} else {"enabled"}});
        if !matches!(control, ResolvedReasoning::Enabled { effort: Some(_) }) {
            return Ok(control);
        }
    }
    let level = native_effort(model, &control)?;
    if hint(model, "reasoningEffort") == false {
        if explicit {
            return Err(Unsupported);
        }
        return Ok(ResolvedReasoning::ProviderDefault);
    }
    body["reasoning_effort"] = json!(level);
    Ok(control)
}

fn messages_reasoning(
    model: &Model,
    control: ResolvedReasoning,
    explicit: bool,
    body: &mut Value,
) -> ResolvedReasoning {
    if control == ResolvedReasoning::Disabled {
        body["thinking"] = json!({"type":"disabled"});
    } else if explicit || hint(model, "thinkingMode") == "adaptive" {
        body["thinking"] = json!({"type":"adaptive"});
        if let ResolvedReasoning::Enabled {
            effort: Some(level),
        } = &control
        {
            body["output_config"]["effort"] = json!(level);
        }
    } else {
        return ResolvedReasoning::ProviderDefault;
    }
    control
}

fn tools(api: Protocol, tools: &[Tool], choice: &ToolChoice, body: &mut Value) {
    if tools.is_empty() {
        return;
    }
    body["tools"] = Value::Array(tools.iter().map(|t| tool_definition(api, t)).collect());
    body["tool_choice"] = match (api, choice) {
        (_, ToolChoice::Auto) => return,
        (Anthropic, ToolChoice::None) => json!({"type":"none"}),
        (Anthropic, ToolChoice::Required) => json!({"type":"any"}),
        (_, ToolChoice::None) => json!("none"),
        (_, ToolChoice::Required) => json!("required"),
        (_, ToolChoice::Named(name)) => named_tool(api, name),
    };
}

fn tool_definition(api: Protocol, tool: &Tool) -> Value {
    match api {
        Chat => json!({
            "type": "function",
            "function": {
                "name": tool.name, "description": tool.description, "parameters": tool.parameters
            }
        }),
        Responses => json!({
            "type": "function", "name": tool.name,
            "description": tool.description, "parameters": tool.parameters
        }),
        Anthropic => json!({
            "name": tool.name, "description": tool.description, "input_schema": tool.parameters
        }),
    }
}

fn named_tool(api: Protocol, name: &str) -> Value {
    match api {
        Chat => json!({"type":"function","function":{"name":name}}),
        Responses => json!({"type":"function","name":name}),
        Anthropic => json!({"type":"tool","name":name}),
    }
}

fn content(api: Protocol, c: &Content) -> Result<Value, CallError> {
    Ok(match c {
        Content::Text(s) => json!({"type":if api==Responses{"input_text"}else{"text"},"text":s}),
        Content::Image { media_type, bytes } | Content::Attachment { media_type, bytes } => {
            let image = matches!(c, Content::Image { .. });
            let encoded = STANDARD.encode(bytes);
            let data = format!("data:{media_type};base64,{encoded}");
            match (api, image) {
                (Chat, true) => json!({"type":"image_url","image_url":{"url":data}}),
                (Chat, false) => {
                    json!({"type":"file","file":{"filename":"attachment","file_data":data}})
                }
                (Responses, true) => json!({"type":"input_image","image_url":data}),
                (Responses, false) => {
                    json!({"type":"input_file","filename":"attachment","file_data":data})
                }
                (Anthropic, _) => {
                    json!({"type":if image{"image"}else{"document"},"source":{"type":"base64","media_type":media_type,"data":encoded}})
                }
            }
        }
    })
}

fn messages(model: &Model, ctx: &Context, body: &mut Value) -> Result<(), CallError> {
    let mut items = Vec::new();
    if let Some(system) = &ctx.system {
        system_message(model, system, body, &mut items);
    }
    let mut previous_was_tool = false;
    for message in &ctx.messages {
        append_message(model, message, previous_was_tool, &mut items)?;
        previous_was_tool = matches!(message, Message::Tool { .. });
    }
    let field = if model.protocol() == Responses {
        "input"
    } else {
        "messages"
    };
    body[field] = Value::Array(items);
    Ok(())
}

fn system_message(model: &Model, system: &str, body: &mut Value, items: &mut Vec<Value>) {
    match model.protocol() {
        Chat => {
            let role = if hint(model, "developerRole") == true {
                "developer"
            } else {
                "system"
            };
            items.push(json!({"role": role, "content": system}));
        }
        Responses => body["instructions"] = json!(system),
        Anthropic => body["system"] = json!(system),
    }
}

fn append_message(
    model: &Model,
    message: &Message,
    previous_was_tool: bool,
    items: &mut Vec<Value>,
) -> Result<(), CallError> {
    let api = model.protocol();
    match message {
        Message::AssistantText(text) => items.push(text_message(api, "assistant", text)),
        Message::User(text) => items.push(text_message(api, "user", text)),
        Message::UserContent(parts) => {
            let values = parts
                .iter()
                .map(|p| content(api, p))
                .collect::<Result<Vec<_>, _>>()?;
            items.push(json!({"role":"user","content":values}));
        }
        Message::Assistant(reply) => return assistant(model, reply, items),
        Message::Tool {
            id,
            content,
            failed,
        } => {
            return tool_result(model, id, content, *failed, previous_was_tool, items);
        }
    }
    Ok(())
}

fn text_message(api: Protocol, role: &str, text: &str) -> Value {
    if api == Anthropic {
        json!({"role": role, "content": [{"type": "text", "text": text}]})
    } else {
        json!({"role": role, "content": text})
    }
}

fn assistant(model: &Model, reply: &Reply, items: &mut Vec<Value>) -> Result<(), CallError> {
    if !reply.images.is_empty() {
        return Err(Unsupported);
    }
    match model.protocol() {
        Chat => items.push(chat_reply(model, reply)),
        Responses => append_response_items(reply, items),
        Anthropic => items.push(anthropic_reply(reply)),
    }
    Ok(())
}

fn chat_reply(model: &Model, reply: &Reply) -> Value {
    let mut message = json!({"role":"assistant","content":reply.text});
    if !reply.calls.is_empty() {
        let calls = reply.calls.iter().map(|call| {
            json!({
                "id": call.id, "type": "function",
                "function": {"name": call.name, "arguments": call.arguments.to_string()}
            })
        });
        message["tool_calls"] = Value::Array(calls.collect());
    }
    if reply.may_replay_reasoning(model) && hint(model, "assistantReasoningContent") == true {
        message["reasoning_content"] = json!(reply.reasoning);
    }
    message
}

fn append_response_items(reply: &Reply, items: &mut Vec<Value>) {
    if !reply.text.is_empty() {
        items.push(json!({"role":"assistant","content":reply.text}));
    }
    for call in &reply.calls {
        items.push(json!({
            "type": "function_call", "call_id": call.id,
            "name": call.name, "arguments": call.arguments.to_string()
        }));
    }
}

fn anthropic_reply(reply: &Reply) -> Value {
    let mut blocks = Vec::new();
    if !reply.text.is_empty() {
        blocks.push(json!({"type":"text","text":reply.text}));
    }
    for call in &reply.calls {
        blocks.push(json!({
            "type": "tool_use", "id": call.id, "name": call.name, "input": call.arguments
        }));
    }
    json!({"role":"assistant","content":blocks})
}

fn tool_result(
    model: &Model,
    id: &str,
    content: &str,
    failed: bool,
    previous_was_tool: bool,
    items: &mut Vec<Value>,
) -> Result<(), CallError> {
    // Only OpenAI encodes failure as additional input text.
    let api = model.protocol();
    let text = if failed && api != Anthropic {
        if !model.capabilities().input.contains(&Modality::Text) {
            return Err(Unsupported);
        }
        std::borrow::Cow::Owned(format!("Tool failed: {content}"))
    } else {
        std::borrow::Cow::Borrowed(content)
    };
    match api {
        Chat => items.push(json!({"role":"tool","tool_call_id":id,"content":text})),
        Responses => items.push(json!({"type":"function_call_output","call_id":id,"output":text})),
        Anthropic => return anthropic_result(items, previous_was_tool, id, content, failed),
    }
    Ok(())
}

fn anthropic_result(
    items: &mut Vec<Value>,
    previous_was_tool: bool,
    id: &str,
    content: &str,
    failed: bool,
) -> Result<(), CallError> {
    if !previous_was_tool {
        items.push(json!({"role":"user","content":[]}));
    }
    let last = items.last_mut().ok_or(Invalid)?;
    let blocks = last["content"].as_array_mut().ok_or(Invalid)?;
    blocks.push(json!({
        "type": "tool_result", "tool_use_id": id, "content": content, "is_error": failed
    }));
    Ok(())
}
