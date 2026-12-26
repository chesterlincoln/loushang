use super::*;
use CallError::Unsupported;
use Protocol::{
    AnthropicMessages as Anthropic, OpenAiCompletions as Chat, OpenAiResponses as Responses,
};
use base64::{Engine, engine::general_purpose::STANDARD};

fn hint<'a>(m: &'a Model, key: &str) -> &'a Value {
    m.transport
        .as_ref()
        .and_then(|t| t.adapter.get(key))
        .unwrap_or(&Value::Null)
}

pub(super) fn body(model: &Model, r: Request<'_>) -> Result<Value, CallError> {
    let api = model.protocol();
    if let ToolChoice::Named(ref name) = r.generation.tool_choice
        && !r.context.tools.iter().any(|t| t.name == *name)
    {
        return Err(CallError::InvalidInput);
    }
    if r.context.tools.is_empty() && r.generation.tool_choice == ToolChoice::Required {
        return Err(CallError::InvalidInput);
    }
    let mut b = json!({"model":model.upstream_id(),"stream":r.streaming});
    let g = r.generation;
    g.validate_numbers(model)?;
    if let Some(t) = g.temperature.or(model.defaults().temperature) {
        if !model.capabilities().temperature {
            return Err(Unsupported);
        }
        b["temperature"] = json!(t);
    }
    let limit = g.max_output_tokens.or(model.defaults().max_output_tokens);
    if let Some(n) = limit {
        match api {
            Responses if hint(model, "maxOutputTokens") == false => {
                if g.max_output_tokens.is_some() {
                    return Err(Unsupported);
                }
            }
            Responses => b["max_output_tokens"] = json!(n),
            Chat => {
                b[hint(model, "maxOutputTokensField")
                    .as_str()
                    .unwrap_or("max_tokens")] = json!(n)
            }
            Anthropic => b["max_tokens"] = json!(n),
        }
    } else if api == Anthropic {
        let cap = model.capabilities();
        b["max_tokens"] = json!(cap.max_tokens.unwrap_or(cap.context_window).min(4096));
    }
    if api == Chat && r.streaming && hint(model, "streamingUsage") == true {
        b["stream_options"] = json!({"include_usage":true});
    }
    if api == Responses || (api == Chat && hint(model, "store") == false) {
        b["store"] = json!(false);
    }
    if let Some(k) = &g.cache_key {
        if api != Responses || hint(model, "promptCacheKey") == false {
            return Err(Unsupported);
        }
        b["prompt_cache_key"] = json!(k);
    }
    messages(model, r.context, &mut b)?;
    if let Some(retention) = g.cache_retention {
        let long = retention == CacheRetention::Long;
        if long && hint(model, "longCacheRetention") == false {
            return Err(Unsupported);
        }
        match api {
            Responses => {
                b["prompt_cache_retention"] = json!(if long { "24h" } else { "in-memory" })
            }
            Anthropic => {
                let last = b["messages"]
                    .as_array_mut()
                    .and_then(|v| v.last_mut())
                    .ok_or(Unsupported)?;
                let block = last["content"]
                    .as_array_mut()
                    .and_then(|v| v.last_mut())
                    .ok_or(Unsupported)?;
                block["cache_control"] = json!({"type":"ephemeral","ttl":if long{"1h"}else{"5m"}});
            }
            Chat => return Err(Unsupported),
        }
    }
    reasoning(model, g, &mut b)?;

    tools(api, &r.context.tools, &g.tool_choice, &mut b);
    if let Some(schema) = r.schema {
        if !model.capabilities().structured_output {
            return Err(Unsupported);
        }
        match api {
            Chat if hint(model, "strictSchema") == false => {
                b["response_format"] = json!({"type":"json_object"});
                b["messages"].as_array_mut().ok_or(Invalid)?.insert(0,json!({"role":"system","content":format!("Return JSON satisfying this schema: {schema}")}));
            }
            Chat => {
                b["response_format"] = json!({"type":"json_schema","json_schema":{"name":"answer","schema":schema,"strict":true}})
            }
            Responses => {
                b["text"] = json!({"format":{"type":"json_schema","name":"answer","schema":schema,"strict":true}})
            }
            Anthropic => return Err(Unsupported),
        }
    }
    Ok(b)
}

fn reasoning(m: &Model, g: &Generation, b: &mut Value) -> Result<(), CallError> {
    if let Reasoning::Effort(e) = &g.reasoning
        && !m.capabilities().reasoning_efforts.contains(e)
    {
        return Err(Unsupported);
    }
    let effort = match &g.reasoning {
        Reasoning::Effort(e) => Some(e.as_str()),
        Reasoning::Default => m.defaults().reasoning_effort.as_deref(),
        Reasoning::Enabled => m.defaults().reasoning_effort.as_deref().or_else(|| {
            m.capabilities()
                .reasoning_efforts
                .iter()
                .find(|e| *e != "none")
                .map(String::as_str)
        }),
        Reasoning::Disabled => Some("none"),
    };
    let explicit = g.reasoning != Reasoning::Default;
    if explicit
        && (!m.capabilities().reasoning
            || effort == Some("none") && m.capabilities().reasoning_required)
    {
        return Err(Unsupported);
    }
    match m.protocol() {
        Chat => {
            if matches!(
                hint(m, "reasoningFormat").as_str(),
                Some("deepseek" | "moonshot")
            ) && explicit
            {
                b["thinking"] = json!({"type":if effort==Some("none"){"disabled"}else{"enabled"}});
                if effort == Some("none") || g.reasoning == Reasoning::Enabled {
                    return Ok(());
                }
            }
            if let Some(e) = effort {
                if hint(m, "reasoningEffort") == false && explicit {
                    return Err(Unsupported);
                }
                if hint(m, "reasoningEffort") != false {
                    b["reasoning_effort"] = json!(e);
                }
            } else if explicit {
                return Err(Unsupported);
            }
        }
        Responses => {
            if let Some(e) = effort {
                b["reasoning"] = json!({"effort":e});
            } else if explicit {
                return Err(Unsupported);
            }
        }
        Anthropic => {
            if effort == Some("none") {
                b["thinking"] = json!({"type":"disabled"});
            } else if explicit || (effort.is_some() && hint(m, "thinkingMode") == "adaptive") {
                b["thinking"] = json!({"type":"adaptive"});
                if let Some(e) = effort {
                    b["output_config"] = json!({"effort":e});
                }
            }
        }
    }
    Ok(())
}

fn tools(api: Protocol, tools: &[Tool], choice: &ToolChoice, b: &mut Value) {
    if tools.is_empty() {
        return;
    }
    b["tools"]=Value::Array(tools.iter().map(|t|match api{
        Chat=>json!({"type":"function","function":{"name":t.name,"description":t.description,"parameters":t.parameters}}),
        Responses=>json!({"type":"function","name":t.name,"description":t.description,"parameters":t.parameters}),
        Anthropic=>json!({"name":t.name,"description":t.description,"input_schema":t.parameters}),
    }).collect());
    b["tool_choice"] = match (api, choice) {
        (_, ToolChoice::Auto) => return,
        (Anthropic, ToolChoice::None) => json!({"type":"none"}),
        (Anthropic, ToolChoice::Required) => json!({"type":"any"}),
        (_, ToolChoice::None) => json!("none"),
        (_, ToolChoice::Required) => json!("required"),
        (Chat, ToolChoice::Named(n)) => json!({"type":"function","function":{"name":n}}),
        (Responses, ToolChoice::Named(n)) => json!({"type":"function","name":n}),
        (Anthropic, ToolChoice::Named(n)) => json!({"type":"tool","name":n}),
    };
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

fn messages(m: &Model, ctx: &Context, b: &mut Value) -> Result<(), CallError> {
    let api = m.protocol();
    let mut items = Vec::new();
    if let Some(system) = &ctx.system {
        match api{
            Chat=>items.push(json!({"role":if hint(m,"developerRole")==true{"developer"}else{"system"},"content":system})),
            Responses=>b["instructions"]=json!(system),
            Anthropic=>b["system"]=json!(system),
        }
    }
    let mut tool_group = false;
    for message in &ctx.messages {
        match message {
            Message::AssistantText(text) => {
                let content = if api == Anthropic {
                    json!([{"type":"text","text":text}])
                } else {
                    json!(text)
                };
                items.push(json!({"role":"assistant","content":content}));
            }
            Message::User(text) => {
                let value = if api == Anthropic {
                    json!([{"type":"text","text":text}])
                } else {
                    json!(text)
                };
                items.push(json!({"role":"user","content":value}));
            }
            Message::UserContent(parts) => {
                let values = parts
                    .iter()
                    .map(|p| content(api, p))
                    .collect::<Result<Vec<_>, _>>()?;
                items.push(json!({"role":"user","content":values}));
            }
            Message::Assistant(r) => {
                if !r.images.is_empty() {
                    return Err(Unsupported);
                }
                match api {
                    Chat => {
                        let mut a = json!({"role":"assistant","content":r.text});
                        if !r.calls.is_empty() {
                            a["tool_calls"]=Value::Array(r.calls.iter().map(|t|json!({
                                "id":t.id,"type":"function","function":{"name":t.name,"arguments":t.arguments.to_string()}
                            })).collect());
                        }
                        if r.may_replay_reasoning(m) && hint(m, "assistantReasoningContent") == true
                        {
                            a["reasoning_content"] = json!(r.reasoning);
                        }
                        items.push(a);
                    }
                    Responses => {
                        if !r.text.is_empty() {
                            items.push(json!({"role":"assistant","content":r.text}));
                        }
                        for t in &r.calls {
                            items.push(json!({"type":"function_call","call_id":t.id,"name":t.name,"arguments":t.arguments.to_string()}));
                        }
                    }
                    Anthropic => {
                        let mut blocks = vec![];
                        if !r.text.is_empty() {
                            blocks.push(json!({"type":"text","text":r.text}));
                        }
                        for t in &r.calls {
                            blocks.push(json!({"type":"tool_use","id":t.id,"name":t.name,"input":t.arguments}));
                        }
                        items.push(json!({"role":"assistant","content":blocks}));
                    }
                }
            }
            Message::Tool {
                id,
                content,
                failed,
            } => {
                // Only OpenAI encodes failure as additional input text.
                let text = if *failed && api != Anthropic {
                    if !m.capabilities().input.contains(&Modality::Text) {
                        return Err(Unsupported);
                    }
                    std::borrow::Cow::Owned(format!("Tool failed: {content}"))
                } else {
                    std::borrow::Cow::Borrowed(content.as_str())
                };
                match api {
                    Chat => items.push(json!({"role":"tool","tool_call_id":id,"content":text})),
                    Responses => items
                        .push(json!({"type":"function_call_output","call_id":id,"output":text})),
                    Anthropic => {
                        if !tool_group {
                            items.push(json!({"role":"user","content":[]}));
                        }
                        let last = items.last_mut().ok_or(Invalid)?;
                        last["content"].as_array_mut().ok_or(Invalid)?.push(json!({"type":"tool_result","tool_use_id":id,"content":content,"is_error":failed}));
                    }
                }
            }
        }
        tool_group = matches!(message, Message::Tool { .. });
    }
    b[if api == Responses {
        "input"
    } else {
        "messages"
    }] = Value::Array(items);
    Ok(())
}
