use loushang::ai::*;
use serde_json::{Value, json};

fn excerpt(s: &str) -> Context {
    let mut ctx = Context::user("first");
    ctx.messages.push(Message::AssistantText(s.into()));
    ctx.messages.push(Message::User("next".into()));
    ctx
}

const NOTE: &str = " saved\n片段 ";
struct Read;
#[async_trait::async_trait]
impl Adapter for Read {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        assert_eq!(r.context.messages, excerpt(NOTE).messages);
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("{}".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

fn lab(protocol: &str, text: bool) -> Model {
    let mut doc: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    let binding = &mut doc["bindings"][0];
    binding["protocol"] = json!(protocol);
    let caps = &mut binding["capabilities"];
    caps["structuredOutput"] = json!(true);
    if !text {
        caps["input"] = json!(["image"])
    }
    Catalog::from_json(&doc.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn preview(model: &Model, context: &Context) -> Result<Value, CallError> {
    HttpAdapter::api_key(model, "offline")?.prepare(Request {
        model,
        context,
        generation: &Generation::default(),
        streaming: false,
        schema: None,
    })
}

#[tokio::test]
async fn preserved_origin_survives_replacing_the_same_name_and_editing_the_label() {
    let original = lab("openai-completions", true);
    let replacement = lab("openai-responses", true);
    assert_eq!(original.id(), replacement.id());
    let opts = CallOptions::with_adapter(Read);
    let first = complete(&original, excerpt(NOTE), opts.clone())
        .await
        .unwrap();
    let other = complete(&replacement, excerpt(NOTE), opts.clone())
        .await
        .unwrap();
    assert_ne!(first, other);
    let (source, _) = first.origin();
    assert_eq!(
        (source.provider(), source.endpoint(), source.model()),
        ("lab", "west", "writer")
    );
    assert_eq!(source.to_string(), "lab:west:writer");
    assert_eq!(source.to_string().parse::<ModelId>().unwrap(), *source);
    assert!(!format!("{:?}", Message::from(first.clone())).contains("{}"));
    assert_eq!(
        other.origin(),
        (replacement.id(), Protocol::OpenAiResponses)
    );
    let streamed = stream(&original, excerpt(NOTE), opts.clone())
        .await
        .unwrap()
        .finish()
        .await
        .unwrap();
    let structured = complete_structured(&original, excerpt(NOTE), json!({"type":"object"}), opts)
        .await
        .unwrap();
    for mut reply in [first, streamed, structured.reply] {
        reply.model = "new:label:only".parse().unwrap();
        assert_eq!(reply.origin(), (original.id(), Protocol::OpenAiCompletions));
    }
}

#[test]
fn excerpt_is_assistant_text_with_no_private_or_tool_fields() {
    for api in [
        "openai-completions",
        "openai-responses",
        "anthropic-messages",
    ] {
        let model = lab(api, true);
        let ctx = excerpt(NOTE);
        assert!(!format!("{:?}", ctx.messages[1]).contains("片段"));
        let v = preview(&model, &ctx).unwrap();
        let key = if api == "openai-responses" {
            "input"
        } else {
            "messages"
        };
        let rows = v["body"][key].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["role"], "user");
        assert_eq!(rows[2]["role"], "user");
        let expected = if api == "anthropic-messages" {
            json!([{"type":"text","text":NOTE}])
        } else {
            json!(NOTE)
        };
        assert_eq!(rows[1], json!({"role":"assistant","content":expected}));
    }
}

#[tokio::test]
async fn excerpts_are_validated_and_never_pair_with_tool_results() {
    let model = lab("openai-completions", true);
    let image_only = lab("openai-completions", false);
    let only = |text: String| Context {
        messages: vec![Message::AssistantText(text)],
        ..Default::default()
    };
    for (m, ctx, error) in [
        (&model, excerpt(""), CallError::InvalidInput),
        (
            &model,
            only("x".repeat(16 * 1024 * 1024 + 1)),
            CallError::Limit,
        ),
        (&image_only, only(NOTE.into()), CallError::Unsupported),
    ] {
        assert_eq!(preview(m, &ctx).err(), Some(error.clone()));
        assert_eq!(
            complete(m, ctx, CallOptions::with_adapter(Read))
                .await
                .err(),
            Some(error)
        );
    }
    let mut ctx = excerpt(NOTE);
    ctx.messages.insert(
        2,
        Message::Tool {
            id: "fake".into(),
            content: "done".into(),
            failed: false,
        },
    );
    let mut opts = CallOptions::with_adapter(Read);
    assert_eq!(
        complete(&model, ctx.clone(), opts.clone()).await.err(),
        Some(CallError::InvalidInput)
    );
    opts.pairing = Pairing::DropUnpaired;
    assert_eq!(complete(&model, ctx, opts).await.unwrap().repairs, 1);
}

struct UsersOnly;
#[async_trait::async_trait]
impl Adapter for UsersOnly {
    fn supports_assistant_text(&self) -> bool {
        false
    }
    fn prepare(&self, req: Request<'_>) -> Result<Value, CallError> {
        for message in &req.context.messages {
            match message {
                Message::User(_) => {}
                _ => return Err(CallError::Unsupported),
            }
        }
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("an unsupported role must not reach send")
    }
}

#[tokio::test]
async fn adapters_can_explicitly_decline_unknown_roles_without_sending() {
    let model = lab("openai-completions", true);
    let ctx = excerpt(NOTE);
    assert_eq!(
        UsersOnly
            .prepare(Request {
                model: &model,
                context: &ctx,
                generation: &Generation::default(),
                streaming: false,
                schema: None,
            })
            .err(),
        Some(CallError::Unsupported)
    );
    assert_eq!(
        complete(&model, excerpt(NOTE), CallOptions::with_adapter(UsersOnly))
            .await
            .err(),
        Some(CallError::Unsupported)
    );
}

#[test]
fn message_debug_keeps_all_role_payloads_private() {
    for message in [
        Message::User("sensitive".into()),
        Message::UserContent(vec![Content::Text("sensitive".into())]),
        Message::AssistantText("sensitive".into()),
        Message::Tool {
            id: "sensitive".into(),
            content: "sensitive".into(),
            failed: true,
        },
    ] {
        assert!(!format!("{message:#?}").contains("sensitive"));
    }
}

struct Legacy;
#[async_trait::async_trait]
impl Adapter for Legacy {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        assert!(
            r.context
                .messages
                .iter()
                .all(|m| matches!(m, Message::User(_)))
        );
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("legacy".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn legacy_adapter_is_not_called_with_unrecognized_excerpts() {
    let model = lab("openai-completions", true);
    let mut opts = CallOptions::with_adapter(Legacy);
    assert_eq!(
        complete(&model, Context::user("ok"), opts.clone())
            .await
            .unwrap()
            .text,
        "legacy"
    );
    let (tx, mut rx) = tokio::sync::mpsc::channel(10);
    opts.trace = Some(tx);
    opts.max_attempts = 3;
    assert_eq!(
        complete(&model, excerpt(NOTE), opts.clone()).await.err(),
        Some(CallError::Unsupported)
    );
    assert_eq!(
        stream(&model, excerpt(NOTE), opts.clone()).await.err(),
        Some(CallError::Unsupported)
    );
    assert_eq!(
        complete_structured(&model, excerpt(NOTE), json!({"type":"object"}), opts)
            .await
            .err(),
        Some(CallError::Unsupported)
    );
    assert!(rx.recv().await.is_none());
    let adapter = HttpAdapter::api_key(&model, "offline").unwrap();
    assert!(adapter.supports_assistant_text());
}
