use loushang::ai::*;
use serde_json::Value;

struct Offline;

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, output: &Output) -> Result<(), CallError> {
        output
            .emit(Part::Reasoning("synthetic-private-marker".into()))
            .await?;
        output.emit(Part::Text("public answer".into())).await?;
        output.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn restoring_a_builtin_id_does_not_forward_project_reasoning() {
    const ID: &str = "deepseek:openai-completions:deepseek-v4-pro";
    let external = include_str!("../data/lab.json")
        .replace("lab:west:writer", ID)
        .replace("\"reasoning\": false", "\"reasoning\": true");
    let local = CatalogLayers {
        project: &[&external],
        ..Default::default()
    }
    .build()
    .unwrap();
    let from = local.resolve(ID).unwrap();
    let restored = Catalog::builtin().unwrap();
    let to = restored.resolve(ID).unwrap();
    assert_eq!(from.id(), to.id());
    assert_ne!(from.base_url(), to.base_url());
    let mut context = Context::user("hello");
    let reply = complete(from, context.clone(), CallOptions::with_adapter(Offline))
        .await
        .unwrap();
    assert_eq!(reply.reasoning, "synthetic-private-marker");
    let debug = format!("{reply:?}");
    for private in [
        "synthetic-private-marker",
        "public answer",
        "inference.example.org",
        "digest",
    ] {
        assert!(!debug.contains(private));
    }
    context.messages.push(reply.into());
    context.messages.push(Message::User("continue".into()));
    let prepared = HttpAdapter::api_key(to, "test-only")
        .unwrap()
        .prepare(Request {
            model: to,
            context: &context,
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        })
        .unwrap();
    assert_eq!(prepared["body"]["messages"][1]["content"], "public answer");
    assert!(
        prepared["body"]["messages"][1]
            .get("reasoning_content")
            .is_none()
    );
}

struct InspectHistory(&'static str);
#[async_trait::async_trait]
impl Adapter for InspectHistory {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let Message::Assistant(reply) = &request.context.messages[1] else {
            return Err(CallError::InvalidInput);
        };
        if reply.reasoning != self.0 || reply.text != "public answer" {
            return Err(CallError::InvalidInput);
        }
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("{}".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn adapters_receive_private_history_only_for_the_original_binding() {
    let file =
        include_str!("../data/lab.json").replace("\"reasoning\": false", "\"reasoning\": true");
    let load = |json: &str| {
        CatalogLayers {
            user: &[json],
            project: &[],
        }
        .build()
        .unwrap()
    };
    let first = load(&file);
    let model = first.resolve("lab/writer").unwrap();
    let reply = complete(
        model,
        Context::user("hello"),
        CallOptions::with_adapter(Offline),
    )
    .await
    .unwrap();
    let mut history = Context::user("hello");
    history.messages.push(reply.clone().into());
    history.messages.push(Message::User("continue".into()));
    let same = load(&file);
    complete(
        same.get(model.id()).unwrap(),
        history.clone(),
        CallOptions::with_adapter(InspectHistory("synthetic-private-marker")),
    )
    .await
    .unwrap();
    for other in [
        load(&file.replace("8192", "4096")),
        Catalog::from_json(&file).unwrap(),
    ] {
        complete(
            other.get(model.id()).unwrap(),
            history.clone(),
            CallOptions::with_adapter(InspectHistory("")),
        )
        .await
        .unwrap();
    }
    assert_eq!(reply.reasoning, "synthetic-private-marker");
}

struct UseTool;

#[async_trait::async_trait]
impl Adapter for UseTool {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, output: &Output) -> Result<(), CallError> {
        output.emit(Part::Text("public answer".into())).await?;
        output
            .emit(Part::Reasoning("same-route-note".into()))
            .await?;
        output
            .emit(Part::ToolStart {
                index: 0,
                id: "call-1".into(),
                name: "clock".into(),
            })
            .await?;
        output
            .emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
        output.emit(Part::End(Stop::ToolUse)).await
    }
}

#[tokio::test]
async fn same_binding_tool_roundtrip_keeps_reasoning_and_call_pair() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let mut context = Context::user("time?");
    context.tools.push(Tool {
        name: "clock".into(),
        description: "current time".into(),
        parameters: serde_json::json!({"type": "object"}),
    });
    let reply = complete(model, context.clone(), CallOptions::with_adapter(UseTool))
        .await
        .unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    context.messages.push(reply.into());
    context.messages.push(Message::Tool {
        id: "call-1".into(),
        content: "09:00".into(),
        failed: false,
    });
    let prepared = HttpAdapter::api_key(model, "test-only")
        .unwrap()
        .prepare(Request {
            model,
            context: &context,
            generation: &Generation::default(),
            streaming: true,
            schema: None,
        })
        .unwrap();
    let messages = &prepared["body"]["messages"];
    assert_eq!(messages[1]["reasoning_content"], "same-route-note");
    assert_eq!(messages[1]["tool_calls"][0]["id"], "call-1");
    assert_eq!(messages[2]["tool_call_id"], "call-1");
}

#[tokio::test]
async fn changing_public_id_cannot_move_reasoning_to_another_model() {
    let catalog = Catalog::builtin().unwrap();
    let from = catalog.resolve("deepseek/deepseek-flash").unwrap();
    let to = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let mut history = Context::user("hello");
    let mut reply = complete(from, history.clone(), CallOptions::with_adapter(Offline))
        .await
        .unwrap();
    reply.model = to.id().clone();
    history.messages.push(reply.into());
    history.messages.push(Message::User("continue".into()));
    let reply = stream(to, history, CallOptions::with_adapter(InspectHistory("")))
        .await
        .unwrap()
        .finish()
        .await
        .unwrap();
    assert_eq!(reply.text, "{}");
}

#[tokio::test]
async fn copied_reasoning_cannot_borrow_the_destination_replies_origin() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let mut context = Context::user("hello");
    let mut reply = complete(model, context.clone(), CallOptions::with_adapter(Offline))
        .await
        .unwrap();
    reply.reasoning = "copied-from-a-different-model".into();
    context.messages.push(reply.into());
    context.messages.push(Message::User("continue".into()));
    let adapter = HttpAdapter::api_key(model, "test-only").unwrap();
    let request = adapter
        .prepare(Request {
            model,
            context: &context,
            generation: &Generation::default(),
            streaming: true,
            schema: None,
        })
        .unwrap();
    assert!(
        request["body"]["messages"][1]
            .get("reasoning_content")
            .is_none()
    );
    complete(
        model,
        context.clone(),
        CallOptions::with_adapter(InspectHistory("")),
    )
    .await
    .unwrap();
    let Message::Assistant(original) = &context.messages[1] else {
        panic!()
    };
    assert_eq!(original.reasoning, "copied-from-a-different-model");
}

#[tokio::test]
async fn same_address_with_different_endpoint_labels_is_a_new_binding() {
    let file = include_str!("../data/lab.json")
        .replace("\"reasoning\": false", "\"reasoning\": true")
        .replace("\"id\":", r#""region":"cn","lane":"coding","id":"#);
    let first = Catalog::from_json(&file).unwrap();
    let original = first.resolve("lab/writer").unwrap();
    let mut ctx = Context::user("hello");
    let reply = complete(original, ctx.clone(), CallOptions::with_adapter(Offline))
        .await
        .unwrap();
    ctx.messages.push(reply.into());
    ctx.messages.push(Message::User("continue".into()));
    for document in [
        file.replace("\"cn\"", "\"global\""),
        file.replace("coding", "other"),
    ] {
        let catalog = Catalog::from_json(&document).unwrap();
        complete(
            catalog.get(original.id()).unwrap(),
            ctx.clone(),
            CallOptions::with_adapter(InspectHistory("")),
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn structured_calls_also_filter_a_different_origin() {
    let catalog = Catalog::builtin().unwrap();
    let from = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let to = catalog.resolve("deepseek/deepseek-flash").unwrap();
    let mut ctx = Context::user("hello");
    let reply = complete(from, ctx.clone(), CallOptions::with_adapter(Offline))
        .await
        .unwrap();
    ctx.messages.push(reply.into());
    ctx.messages.push(Message::User("continue".into()));
    let output = complete_structured(
        to,
        ctx,
        serde_json::json!({"type":"object"}),
        CallOptions::with_adapter(InspectHistory("")),
    )
    .await
    .unwrap();
    assert_eq!(output.value, serde_json::json!({}));
}

#[tokio::test]
async fn edited_assistant_content_never_carries_the_original_reasoning() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let mut context = Context::user("time?");
    context.tools.push(Tool {
        name: "clock".into(),
        description: "current time".into(),
        parameters: serde_json::json!({"type":"object"}),
    });
    let reply = complete(model, context.clone(), CallOptions::with_adapter(UseTool))
        .await
        .unwrap();
    let adapter = HttpAdapter::api_key(model, "test-only").unwrap();
    let changes: [fn(&mut Reply); 4] = [
        |r| r.calls[0].id = "edited".into(),
        |r| r.calls[0].name = "edited".into(),
        |r| r.calls[0].arguments = serde_json::json!({"edited":true}),
        |r| r.text = "edited".into(),
    ];
    for edit in changes {
        let mut changed = reply.clone();
        edit(&mut changed);
        let id = changed.calls[0].id.clone();
        let mut pending = context.clone();
        pending.messages.push(changed.into());
        pending.messages.push(Message::Tool {
            id,
            content: "09:00".into(),
            failed: false,
        });
        let request = adapter
            .prepare(Request {
                model,
                context: &pending,
                generation: &Generation::default(),
                streaming: false,
                schema: None,
            })
            .unwrap();
        assert!(
            request["body"]["messages"][1]
                .get("reasoning_content")
                .is_none()
        );
    }
    assert_eq!(reply.reasoning, "same-route-note");
}

#[test]
fn direct_prepare_requires_the_adapter_binding_even_when_names_match() {
    let original = include_str!("../data/lab.json");
    let personal = Catalog::from_json(original).unwrap();
    let changed = Catalog::from_json(&original.replace("inference.", "new.")).unwrap();
    let model = personal.resolve("lab/writer").unwrap();
    let target = changed.get(model.id()).unwrap();
    let adapter = HttpAdapter::api_key(target, "test-only").unwrap();
    assert_eq!(
        adapter.prepare(Request {
            model,
            context: &Context::user("hello"),
            generation: &Generation::default(),
            streaming: false,
            schema: None
        }),
        Err(CallError::Authentication)
    );
}

#[tokio::test]
async fn pairing_repairs_drop_reasoning_after_removing_an_unanswered_call() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let mut context = Context::user("time?");
    context.tools.push(Tool {
        name: "clock".into(),
        description: "current time".into(),
        parameters: serde_json::json!({"type":"object"}),
    });
    let reply = complete(model, context.clone(), CallOptions::with_adapter(UseTool))
        .await
        .unwrap();
    assert_eq!(reply.text, "public answer");
    assert!(!reply.reasoning.is_empty());
    context.messages.push(reply.into());
    context.messages.push(Message::User("continue".into()));
    let mut options = CallOptions::with_adapter(InspectHistory(""));
    options.pairing = Pairing::DropUnpaired;
    let reply = complete(model, context, options).await.unwrap();
    assert_eq!(reply.repairs, 1);
}

#[tokio::test]
async fn responses_never_serializes_private_reasoning_text() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("dashscope/qwen4-max").unwrap();
    let mut context = Context::user("hello");
    let reply = complete(model, context.clone(), CallOptions::with_adapter(Offline))
        .await
        .unwrap();
    assert_eq!(reply.reasoning, "synthetic-private-marker");
    context.messages.push(reply.into());
    context.messages.push(Message::User("next".into()));
    let request = HttpAdapter::api_key(model, "test-only")
        .unwrap()
        .prepare(Request {
            model,
            context: &context,
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        })
        .unwrap();
    let body = request["body"].to_string();
    assert!(body.contains("public answer"));
    assert!(!body.contains("synthetic-private-marker"));
}
