use loushang::ai::*;
use serde_json::{Value, json};
fn lab() -> (Value, Context) {
    let mut doc: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    doc["bindings"][0]["protocol"] = json!("openai-responses");
    (doc, Context::user("inspect"))
}
fn preview(
    doc: Value,
    context: &Context,
    generation: Generation,
    streaming: bool,
) -> Result<Value, CallError> {
    let c = Catalog::from_json(&doc.to_string()).unwrap();
    let model = c.resolve("lab/writer").unwrap();
    HttpAdapter::api_key(model, "offline")?.prepare(Request {
        model,
        context,
        generation: &generation,
        streaming,
        schema: None,
    })
}
#[test]
fn unsupported_stream() {
    let (mut d, c) = lab();
    d["bindings"][0]["capabilities"]["stream"] = json!(false);
    assert_eq!(
        preview(d, &c, Generation::default(), true).err(),
        Some(CallError::Unsupported)
    );
}
#[test]
fn unsupported_tool() {
    let (mut d, mut c) = lab();
    d["bindings"][0]["capabilities"]["toolUse"] = json!(false);
    c.tools.push(Tool {
        name: "clock".into(),
        description: "time".into(),
        parameters: json!({"type":"object"}),
    });
    assert_eq!(
        preview(d, &c, Generation::default(), false).err(),
        Some(CallError::Unsupported)
    );
}
#[test]
fn malformed_tool_definition() {
    let (d, mut c) = lab();
    c.tools.push(Tool {
        name: "clock".into(),
        description: "time".into(),
        parameters: json!({"type":"object","properties":{"id":{"type":"bad"}}}),
    });
    assert_eq!(
        preview(d, &c, Generation::default(), false).err(),
        Some(CallError::InvalidInput)
    );
}

struct Reject;
#[async_trait::async_trait]
impl Adapter for Reject {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        panic!("invalid request reached an adapter")
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("never send")
    }
}

struct Local;
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(match &r.generation.tool_choice {
            ToolChoice::Named(n) => json!(n),
            _ => Value::Null,
        })
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(name) = body.as_str() {
            out.emit(Part::ToolStart {
                index: 0,
                id: "first".into(),
                name: name.into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            return out.emit(Part::End(Stop::ToolUse)).await;
        }
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
fn tool(name: &str) -> Tool {
    Tool {
        name: name.into(),
        description: "Read the clock".into(),
        parameters: json!({"type":"object"}),
    }
}
fn model(doc: &Value) -> Model {
    Catalog::from_json(&doc.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

async fn invalid(doc: &Value, ctx: Context, generation: Generation, error: CallError) {
    assert_eq!(
        preview(doc.clone(), &ctx, generation.clone(), false).err(),
        Some(error.clone())
    );
    let opts = CallOptions {
        generation,
        ..CallOptions::with_adapter(Reject)
    };
    assert_eq!(complete(&model(doc), ctx, opts).await.err(), Some(error));
}

#[tokio::test]
async fn definition_and_name_limits_match_in_sdk_and_preview() {
    let (doc, mut ctx) = lab();
    for n in ["", "bad name", "bad.name", "名字", &"t".repeat(65)] {
        ctx.tools = vec![tool(n)];
        invalid(
            &doc,
            ctx.clone(),
            Generation::default(),
            CallError::InvalidInput,
        )
        .await;
    }
    ctx.tools = vec![tool("read"), tool("read")];
    invalid(
        &doc,
        ctx.clone(),
        Generation::default(),
        CallError::InvalidInput,
    )
    .await;
    ctx.tools = (0..128).map(|i| tool(&format!("t_{i}"))).collect();
    ctx.tools[127] = tool(&"T".repeat(64));
    let g = Generation {
        tool_choice: ToolChoice::Named("T".repeat(64)),
        ..Default::default()
    };
    preview(doc.clone(), &ctx, g.clone(), false).unwrap();
    let chosen = complete(
        &model(&doc),
        ctx.clone(),
        CallOptions {
            generation: g,
            ..CallOptions::with_adapter(Local)
        },
    )
    .await
    .unwrap();
    assert_eq!(chosen.calls[0].name, "T".repeat(64));
    ctx.tools.push(tool("extra"));
    invalid(
        &doc,
        ctx.clone(),
        Generation::default(),
        CallError::InvalidInput,
    )
    .await;
    ctx.tools.clear();
    for choice in [ToolChoice::Required, ToolChoice::Named("withdrawn".into())] {
        invalid(
            &doc,
            ctx.clone(),
            Generation {
                tool_choice: choice,
                ..Default::default()
            },
            CallError::InvalidInput,
        )
        .await;
    }
    ctx.tools = vec![tool("clock")];
    ctx.tools[0].parameters = json!({"type":"object","properties":{"x":{"type":"bogus"}}});
    invalid(&doc, ctx, Generation::default(), CallError::InvalidInput).await;
}

#[tokio::test]
async fn structured_schema_and_required_tool_cannot_both_succeed() {
    let (mut doc, mut ctx) = lab();
    doc["bindings"][0]["capabilities"]["structuredOutput"] = json!(true);
    let m = model(&doc);
    let http = HttpAdapter::api_key(&m, "offline").unwrap();
    ctx.tools.push(tool("clock"));
    for (choice, schema) in [
        (ToolChoice::Auto, json!({"type":"bad"})),
        (ToolChoice::Required, json!({"type":"object"})),
        (ToolChoice::Named("clock".into()), json!({"type":"object"})),
    ] {
        let g = Generation {
            tool_choice: choice,
            ..Default::default()
        };
        assert_eq!(
            http.prepare(Request {
                model: &m,
                context: &ctx,
                generation: &g,
                streaming: false,
                schema: Some(&schema)
            })
            .err(),
            Some(CallError::InvalidInput)
        );
        let opts = CallOptions {
            generation: g,
            ..CallOptions::with_adapter(Reject)
        };
        assert_eq!(
            complete_structured(&m, ctx.clone(), schema, opts)
                .await
                .err(),
            Some(CallError::InvalidInput)
        );
    }
}

fn result(id: &str) -> Message {
    Message::Tool {
        id: id.into(),
        content: "12:00".into(),
        failed: false,
    }
}

#[tokio::test]
async fn prior_calls_are_not_current_tools_and_results_must_be_adjacent() {
    let (mut doc, mut ctx) = lab();
    let m = model(&doc);
    let mut reply = complete(&m, ctx.clone(), CallOptions::with_adapter(Local))
        .await
        .unwrap();
    reply.stop = Stop::ToolUse;
    reply.calls = ["a", "b"]
        .map(|id| ToolCall {
            id: id.into(),
            name: "withdrawn".into(),
            arguments: json!({}),
        })
        .to_vec();
    ctx.messages.push(reply.into());
    ctx.messages.push(result("b"));
    invalid(
        &doc,
        ctx.clone(),
        Generation::default(),
        CallError::InvalidInput,
    )
    .await;
    let repair = CallOptions {
        pairing: Pairing::DropUnpaired,
        ..CallOptions::with_adapter(Local)
    };
    assert_eq!(
        complete(&m, ctx.clone(), repair.clone())
            .await
            .unwrap()
            .repairs,
        1
    );
    let mut late = ctx.clone();
    late.messages.push(Message::User("next".into()));
    late.messages.push(result("a"));
    invalid(&doc, late, Generation::default(), CallError::InvalidInput).await;
    ctx.messages.push(result("a"));
    assert!(ctx.tools.is_empty());
    preview(doc.clone(), &ctx, Generation::default(), false).unwrap();
    assert_eq!(
        complete(&m, ctx.clone(), CallOptions::with_adapter(Local))
            .await
            .unwrap()
            .repairs,
        0
    );
    for id in ["a", " "] {
        let mut dup = ctx.clone();
        dup.messages.push(result(id));
        invalid(
            &doc,
            dup.clone(),
            Generation::default(),
            CallError::InvalidInput,
        )
        .await;
        assert_eq!(
            complete(&m, dup, repair.clone()).await.err(),
            Some(CallError::InvalidInput)
        );
    }
    doc["bindings"][0]["capabilities"]["toolUse"] = json!(false);
    invalid(&doc, ctx, Generation::default(), CallError::Unsupported).await;
}

#[tokio::test]
async fn unavailable_options_are_rejected_before_any_adapter() {
    let (mut doc, mut ctx) = lab();
    doc["bindings"][0]["capabilities"]["stream"] = json!(false);
    doc["bindings"][0]["capabilities"]["toolUse"] = json!(false);
    let m = model(&doc);
    assert_eq!(
        stream(&m, ctx.clone(), CallOptions::with_adapter(Reject))
            .await
            .err(),
        Some(CallError::Unsupported)
    );
    invalid(
        &doc,
        ctx.clone(),
        Generation {
            cache_key: Some("  ".into()),
            ..Default::default()
        },
        CallError::InvalidInput,
    )
    .await;
    ctx.tools.push(tool("read"));
    invalid(&doc, ctx, Generation::default(), CallError::Unsupported).await;
}

#[tokio::test]
async fn history_validation_does_not_trust_mutable_reply_fields() {
    let (doc, ctx) = lab();
    let m = model(&doc);
    let mut reply = complete(&m, ctx.clone(), CallOptions::with_adapter(Local))
        .await
        .unwrap();
    reply.stop = Stop::ToolUse;
    reply.calls = vec![ToolCall {
        id: "a".into(),
        name: "read".into(),
        arguments: json!({}),
    }];
    let edits: [fn(&mut Reply); 5] = [
        |reply| reply.calls[0].arguments = json!(null),
        |reply| reply.calls[0].id.clear(),
        |reply| reply.calls[0].name = " ".into(),
        |reply| reply.stop = Stop::Complete,
        |reply| reply.calls.push(reply.calls[0].clone()),
    ];
    for edit in edits {
        let mut changed = reply.clone();
        edit(&mut changed);
        let mut input = ctx.clone();
        input.messages.extend([changed.into(), result("a")]);
        invalid(
            &doc,
            input.clone(),
            Generation::default(),
            CallError::InvalidInput,
        )
        .await;
        let repair = CallOptions {
            pairing: Pairing::DropUnpaired,
            ..CallOptions::with_adapter(Reject)
        };
        assert_eq!(
            complete(&m, input, repair).await.err(),
            Some(CallError::InvalidInput)
        );
    }
}

#[tokio::test]
async fn tool_metadata_and_schema_budgets_apply_before_compilation() {
    let (doc, mut ctx) = lab();
    ctx.tools.push(tool("x"));
    let mut nested = json!(0);
    for _ in 0..62 {
        nested = json!([nested])
    }
    ctx.tools[0].parameters = json!({"type":"object","default":nested});
    preview(doc.clone(), &ctx, Generation::default(), false).unwrap();
    ctx.tools[0].parameters["default"] = json!([nested]);
    invalid(&doc, ctx.clone(), Generation::default(), CallError::Limit).await;

    let mut schema = json!({"type":"object","description":""});
    let available = 256 * 1024 - schema.to_string().len();
    schema["description"] = json!("x".repeat(available));
    ctx.tools[0].parameters = schema.clone();
    preview(doc.clone(), &ctx, Generation::default(), false).unwrap();
    schema["description"] = json!("x".repeat(available + 1));
    ctx.tools[0].parameters = schema.clone();
    invalid(&doc, ctx.clone(), Generation::default(), CallError::Limit).await;
    let mut structured = doc.clone();
    structured["bindings"][0]["capabilities"]["structuredOutput"] = json!(true);
    let m = model(&structured);
    let bare = Context::user("go");
    assert_eq!(
        HttpAdapter::api_key(&m, "test")
            .unwrap()
            .prepare(Request {
                model: &m,
                context: &bare,
                generation: &Generation::default(),
                streaming: false,
                schema: Some(&schema)
            })
            .err(),
        Some(CallError::Limit)
    );
    assert_eq!(
        complete_structured(&m, bare, schema, CallOptions::with_adapter(Reject))
            .await
            .err(),
        Some(CallError::Limit)
    );

    ctx.tools[0].parameters = json!({"type":"object","default":vec![0;65533]});
    preview(doc.clone(), &ctx, Generation::default(), false).unwrap();
    ctx.tools[0].parameters["default"]
        .as_array_mut()
        .unwrap()
        .push(json!(0));
    invalid(&doc, ctx.clone(), Generation::default(), CallError::Limit).await;

    ctx.tools[0].parameters = json!({"type":"object"});
    // "x" + "type" + "object" accounts for 11 bytes before the description.
    ctx.tools[0].description = "x".repeat(16 * 1024 * 1024 - 11);
    complete(&model(&doc), ctx.clone(), CallOptions::with_adapter(Local))
        .await
        .unwrap();
    ctx.tools[0].description.push('x');
    invalid(&doc, ctx, Generation::default(), CallError::Limit).await;
}

#[tokio::test]
async fn excessive_history_is_not_erased_by_pair_repair() {
    let (doc, mut ctx) = lab();
    let m = model(&doc);
    let mut reply = complete(&m, ctx.clone(), CallOptions::with_adapter(Local))
        .await
        .unwrap();
    reply.stop = Stop::ToolUse;
    reply.calls.push(ToolCall {
        id: "call".into(),
        name: "withdrawn".into(),
        arguments: json!({"a":"x".repeat(256*1024)}),
    });
    ctx.messages.push(reply.into());
    invalid(&doc, ctx.clone(), Generation::default(), CallError::Limit).await;
    let opts = CallOptions {
        pairing: Pairing::DropUnpaired,
        ..CallOptions::with_adapter(Reject)
    };
    assert_eq!(complete(&m, ctx, opts).await.err(), Some(CallError::Limit));
}

struct Automatic;
#[async_trait::async_trait]
impl Adapter for Automatic {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        assert!(r.schema.is_some());
        assert_eq!(r.generation.tool_choice, ToolChoice::Auto);
        Ok(json!("clock"))
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        Local.send(body, out).await
    }
}

#[tokio::test]
async fn structured_auto_does_not_promote_a_tool_call_to_success() {
    let (mut doc, mut ctx) = lab();
    doc["bindings"][0]["capabilities"]["structuredOutput"] = json!(true);
    ctx.tools.push(tool("clock"));
    assert_eq!(
        complete_structured(
            &model(&doc),
            ctx,
            json!({"type":"object"}),
            CallOptions::with_adapter(Automatic)
        )
        .await
        .err(),
        Some(CallError::InvalidOutput)
    );
}

struct CheckRepair;
#[async_trait::async_trait]
impl Adapter for CheckRepair {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        assert_eq!(
            r.context.messages,
            [
                Message::User("inspect".into()),
                Message::AssistantText("excerpt".into()),
                Message::User("next".into())
            ]
        );
        Ok(Value::Null)
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        Local.send(body, out).await
    }
}

#[tokio::test]
async fn excerpts_interrupt_a_batch_and_preview_never_mutates_history() {
    for api in [
        "openai-completions",
        "openai-responses",
        "anthropic-messages",
    ] {
        let (mut doc, mut ctx) = lab();
        doc["bindings"][0]["protocol"] = json!(api);
        let m = model(&doc);
        let mut r = complete(&m, ctx.clone(), CallOptions::with_adapter(Local))
            .await
            .unwrap();
        r.text.clear();
        r.stop = Stop::ToolUse;
        r.calls.push(ToolCall {
            id: "old".into(),
            name: "clock".into(),
            arguments: json!({}),
        });
        ctx.messages.extend([
            r.into(),
            Message::AssistantText("excerpt".into()),
            result("old"),
            Message::User("next".into()),
        ]);
        let original = ctx.messages.clone();
        assert_eq!(
            preview(doc, &ctx, Generation::default(), false).err(),
            Some(CallError::InvalidInput)
        );
        assert_eq!(ctx.messages, original);
        let repair = CallOptions {
            pairing: Pairing::DropUnpaired,
            ..CallOptions::with_adapter(CheckRepair)
        };
        let answer = complete(&m, ctx, repair).await.unwrap();
        assert_eq!(answer.repairs, 2);
    }
}

#[test]
fn borrowed_preflight_checks_the_actual_metadata_bytes_and_model() {
    let (doc, mut context) = lab();
    let catalog = Catalog::from_json(&doc.to_string()).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let check = |context: &Context| {
        Request {
            model,
            context,
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        }
        .preflight()
    };
    let mut parameters = json!({"type":"object","description":""});
    let room = 256 * 1024 - parameters.to_string().len();
    parameters["description"] = json!("x".repeat(room));
    context.tools.push(Tool {
        name: "inspect".into(),
        description: "details".into(),
        parameters,
    });
    assert_eq!(check(&context), Ok(()));
    context.tools[0].parameters["description"] = json!("x".repeat(room + 1));
    assert_eq!(check(&context), Err(CallError::Limit));
    context.tools.clear();
    assert_eq!(check(&context), Ok(()));
    context.messages.push(Message::Tool {
        id: "unknown".into(),
        content: "ok".into(),
        failed: false,
    });
    assert_eq!(check(&context), Err(CallError::InvalidInput));
    context.messages.pop();
    let strict = Request {
        model,
        context: &context,
        generation: &Generation::default(),
        streaming: false,
        schema: Some(&json!({"type":"object"})),
    };
    assert_eq!(strict.preflight(), Err(CallError::Unsupported));
}
