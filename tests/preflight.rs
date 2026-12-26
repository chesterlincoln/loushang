use loushang::ai::*;
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Local(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn unsupported_assistant_image_is_not_delivered_to_an_adapter() {
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let text_only = c.resolve("lab/writer").unwrap();
    let observed = Arc::new(AtomicUsize::new(0));
    let opts = CallOptions::with_adapter(Local(observed.clone()));
    let mut reply = complete(text_only, Context::user("first"), opts.clone())
        .await
        .unwrap();
    assert_eq!(observed.load(Ordering::SeqCst), 1);
    reply.images.push(Content::Image {
        media_type: "image/png".into(),
        bytes: vec![1],
    });
    let mut next = Context::user("first");
    next.messages.push(reply.into());
    next.messages.push(Message::User("next".into()));
    let result = complete(text_only, next, opts).await;
    assert_eq!(observed.load(Ordering::SeqCst), 1);
    assert_eq!(result.unwrap_err(), CallError::Unsupported);
}

#[test]
fn ordinary_http_preview_rejects_an_unsupported_user_image() {
    let c = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let text_only = c.resolve("lab/writer").unwrap();
    let mut next = Context::default();
    next.messages
        .push(Message::UserContent(vec![Content::Image {
            media_type: "image/png".into(),
            bytes: vec![1],
        }]));
    let http = HttpAdapter::api_key(text_only, "offline").unwrap();
    assert_eq!(
        http.prepare(Request {
            model: text_only,
            context: &next,
            generation: &Generation::default(),
            streaming: false,
            schema: None
        }),
        Err(CallError::Unsupported)
    );
}

use CallError::{InvalidInput, Limit, Unsupported};
use serde_json::json;

const APIS: [&str; 3] = [
    "openai-completions",
    "openai-responses",
    "anthropic-messages",
];
const MIB: usize = 1024 * 1024;
fn target(api: &str, inputs: &[&str], files: bool) -> Model {
    let mut doc: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    let binding = &mut doc["bindings"][0];
    binding["protocol"] = json!(api);
    let caps = &mut binding["capabilities"];
    caps["input"] = json!(inputs);
    caps["structuredOutput"] = json!(true);
    caps["attachment"] = json!(files);
    Catalog::from_json(&doc.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn picture(kind: &str, size: usize) -> Content {
    Content::Image {
        media_type: kind.into(),
        bytes: vec![1; size],
    }
}
fn file(kind: &str) -> Content {
    Content::Attachment {
        media_type: kind.into(),
        bytes: vec![2],
    }
}
fn parts(items: Vec<Content>) -> Context {
    Context {
        messages: vec![Message::UserContent(items)],
        ..Default::default()
    }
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

struct Never;
#[async_trait::async_trait]
impl Recorder for Never {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        panic!("unexpected recording")
    }
    fn finished(&self, _: Outcome<'_>) {
        panic!("unexpected outcome")
    }
}

async fn reject(model: &Model, context: Context, expected: CallError) {
    let seen = Arc::new(AtomicUsize::new(0));
    let mut opts = CallOptions::with_adapter(Local(seen.clone()));
    let (tx, mut rx) = tokio::sync::mpsc::channel(16);
    opts.trace = Some(tx);
    opts.recorder = Some(Arc::new(Never));
    opts.max_attempts = 3;
    assert_eq!(preview(model, &context).err(), Some(expected.clone()));
    assert_eq!(
        complete(model, context.clone(), opts.clone()).await.err(),
        Some(expected.clone())
    );
    assert_eq!(
        stream(model, context.clone(), opts.clone()).await.err(),
        Some(expected.clone())
    );
    assert_eq!(
        complete_structured(model, context.clone(), json!({"type":"object"}), opts)
            .await
            .err(),
        Some(expected.clone())
    );
    // Explicit bindings provide no default credential. Preflight must win over Authentication.
    assert_eq!(
        complete(model, context, CallOptions::default()).await.err(),
        Some(expected)
    );
    assert_eq!(seen.load(Ordering::SeqCst), 0);
    assert!(rx.recv().await.is_none());
}

#[tokio::test]
async fn each_protocol_checks_user_parts_and_preserves_accepted_order() {
    for api in APIS {
        let image = picture("image/png", 1);
        let pdf = file("application/pdf");
        let text = Content::Text("look".into());
        let no_pictures = target(api, &["text"], true);
        let no_files = target(api, &["text", "image"], false);
        let both = target(api, &["text", "image"], true);
        reject(
            &no_pictures,
            parts(vec![text.clone(), image.clone()]),
            Unsupported,
        )
        .await;
        reject(&no_files, parts(vec![pdf.clone()]), Unsupported).await;
        let input = parts(vec![text, image, pdf]);
        let prepared = preview(&both, &input).unwrap();
        let key = if api == APIS[1] { "input" } else { "messages" };
        let blocks = &prepared["body"][key][0]["content"];
        assert_eq!(blocks.as_array().unwrap().len(), 3);
        assert_eq!(blocks[0]["text"], "look");
        match api {
            "openai-completions" => {
                assert_eq!(blocks[1]["image_url"]["url"], "data:image/png;base64,AQ==");
                assert_eq!(
                    blocks[2]["file"]["file_data"],
                    "data:application/pdf;base64,Ag=="
                );
            }
            "openai-responses" => {
                assert_eq!(blocks[1]["image_url"], "data:image/png;base64,AQ==");
                assert_eq!(blocks[2]["file_data"], "data:application/pdf;base64,Ag==");
            }
            _ => {
                assert_eq!(
                    blocks[1]["source"],
                    json!({"type":"base64","media_type":"image/png","data":"AQ=="})
                );
                assert_eq!(
                    blocks[2]["source"],
                    json!({"type":"base64","media_type":"application/pdf","data":"Ag=="})
                );
            }
        }
    }
}

#[tokio::test]
async fn malformed_parts_and_empty_inputs_fail_closed() {
    let model = target(APIS[0], &["text", "image"], true);
    for ctx in [
        Context::default(),
        Context::user(""),
        parts(vec![]),
        Context {
            system: Some(String::new()),
            ..Context::user("go")
        },
    ] {
        reject(&model, ctx, InvalidInput).await;
    }
    for part in [
        Content::Text(String::new()),
        picture("image/png", 0),
        picture("application/pdf", 1),
        file("IMAGE/png"),
        file("text/plain; charset=utf-8"),
        file("a/b,c"),
        file("a/b\n"),
        file("a/b/c"),
        file("a/模"),
        file("/pdf"),
        file("app/"),
        file("app/*"),
        file("a/-pdf"),
        file(&format!("a/{}", "b".repeat(128))),
    ] {
        reject(&model, parts(vec![part]), InvalidInput).await;
    }
    preview(
        &model,
        &parts(vec![
            file(&format!("a/{}", "b".repeat(127))),
            picture("IMAGE/x-icon", 1),
            file("application/vnd.office+zip"),
        ]),
    )
    .unwrap();
    let images_only = target(APIS[1], &["image"], false);
    reject(&images_only, Context::user("text"), Unsupported).await;
    let photo = parts(vec![picture("image/png", 1)]);
    preview(&images_only, &photo).unwrap();
    reject(
        &images_only,
        Context {
            system: Some("instructions".into()),
            ..photo
        },
        Unsupported,
    )
    .await;
}

struct SeePicture;
#[async_trait::async_trait]
impl Adapter for SeePicture {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let Message::Assistant(previous) = &r.context.messages[1] else {
            panic!()
        };
        assert_eq!(previous.images, [picture("image/png", 1)]);
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("seen".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn assistant_history_obeys_the_destination_and_role() {
    for api in APIS {
        let both = target(api, &["text", "image"], true);
        let text = target(api, &["text"], true);
        let mut reply = complete(
            &text,
            Context::user("first"),
            CallOptions::with_adapter(Local(Arc::default())),
        )
        .await
        .unwrap();
        let history = |reply: Reply| Context {
            messages: vec![
                Message::User("first".into()),
                reply.into(),
                Message::User("next".into()),
            ],
            ..Default::default()
        };
        for bad in [
            Content::Text("text".into()),
            file("application/pdf"),
            picture("image/png", 0),
        ] {
            reply.images = vec![bad];
            reject(&both, history(reply.clone()), InvalidInput).await;
        }
        reply.images = vec![picture("image/png", 1)];
        let ctx = history(reply.clone());
        reject(&text, ctx.clone(), Unsupported).await;
        assert_eq!(preview(&both, &ctx).err(), Some(Unsupported));
        assert_eq!(
            complete(&both, ctx, CallOptions::with_adapter(SeePicture))
                .await
                .unwrap()
                .text,
            "seen"
        );
        reply.images.clear();
        reply.text.clear();
        reply.reasoning = "private".into();
        reject(&both, history(reply), InvalidInput).await;
    }
}

#[tokio::test]
async fn input_and_encoded_budgets_are_distinct() {
    let model = target(APIS[0], &["text", "image"], true);
    let opts = CallOptions::with_adapter(Local(Arc::default()));
    reject(
        &model,
        parts(vec![picture("image/png", 8 * MIB + 1)]),
        Limit,
    )
    .await;
    let mut at_limit = parts(vec![
        picture("image/png", 8 * MIB),
        picture("image/png", 8 * MIB),
    ]);
    assert_eq!(preview(&model, &at_limit).err(), Some(Limit));
    complete(&model, at_limit.clone(), opts.clone())
        .await
        .unwrap();
    at_limit.system = Some("!".into());
    reject(&model, at_limit, Limit).await;
    let mut many = parts(vec![Content::Text("x".into()); 65535]);
    complete(&model, many.clone(), opts).await.unwrap();
    many.messages.push(Message::User("extra".into()));
    reject(&model, many, Limit).await;
}
struct Draw;
#[async_trait::async_trait]
impl Adapter for Draw {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Image(picture("image/png", 1))).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn a_generated_picture_is_output_then_input_on_a_new_route() {
    let lab = include_str!("../data/lab.json")
        .replace("\"output\": [\"text\"]", "\"output\": [\"image\"]");
    let catalog = Catalog::from_json(&lab).unwrap();
    let artist = catalog.resolve("lab/writer").unwrap();
    let mut context = Context::user("draw");
    let reply = complete(artist, context.clone(), CallOptions::with_adapter(Draw))
        .await
        .unwrap();
    assert!(reply.text.is_empty());
    assert_eq!(reply.images, [picture("image/png", 1)]);
    context.messages.push(reply.into());
    context.messages.push(Message::User("describe".into()));
    assert_eq!(
        complete(
            artist,
            context.clone(),
            CallOptions::with_adapter(Local(Arc::default()))
        )
        .await
        .err(),
        Some(Unsupported)
    );
    let reader = target(APIS[2], &["text", "image"], false);
    assert_eq!(
        complete(&reader, context, CallOptions::with_adapter(SeePicture))
            .await
            .unwrap()
            .text,
        "seen"
    );
}

#[tokio::test]
async fn utf8_and_historical_payloads_share_the_same_budget() {
    let model = target(APIS[0], &["text", "image"], false);
    let opts = CallOptions::with_adapter(Local(Arc::default()));
    let mut reply = complete(&model, Context::user("first"), opts.clone())
        .await
        .unwrap();
    reply.text = "é".repeat(4 * MIB);
    reply.images.push(picture("image/png", 8 * MIB));
    let mut context = Context {
        messages: vec![reply.into()],
        ..Default::default()
    };
    complete(&model, context.clone(), opts).await.unwrap();
    context.messages.push(Message::User("x".into()));
    reject(&model, context, Limit).await;
}
#[tokio::test]
async fn an_empty_failed_tool_must_not_inject_text_on_an_image_only_route() {
    for api in APIS {
        let model = target(api, &["image"], false);
        let mut ctx = parts(vec![picture("image/png", 1)]);
        let opts = CallOptions::with_adapter(Local(Arc::default()));
        let mut reply = complete(&model, ctx.clone(), opts.clone()).await.unwrap();
        reply.text.clear();
        reply.stop = Stop::ToolUse;
        reply.calls.push(ToolCall {
            id: "a".into(),
            name: "inspect".into(),
            arguments: json!({}),
        });
        ctx.messages.push(reply.into());
        ctx.messages.push(Message::Tool {
            id: "a".into(),
            content: String::new(),
            failed: true,
        });
        // The extension receives a boolean flag. No generated text is required.
        complete(&model, ctx.clone(), opts).await.unwrap();
        let result = preview(&model, &ctx);
        if api == "anthropic-messages" {
            assert_eq!(
                result.unwrap()["body"]["messages"][2]["content"][0],
                json!({"type":"tool_result","tool_use_id":"a","content":"","is_error":true})
            );
        } else {
            assert_eq!(result.err(), Some(Unsupported));
        }
        ctx.messages.pop();
        ctx.messages.push(Message::Tool {
            id: "a".into(),
            content: "text".into(),
            failed: false,
        });
        reject(&model, ctx, Unsupported).await;
    }
}

#[tokio::test]
async fn whitespace_is_preserved_and_assistant_text_requires_text_input() {
    let model = target(APIS[0], &["text"], false);
    let ctx = Context::user(" \n");
    let body = preview(&model, &ctx).unwrap();
    assert_eq!(body["body"]["messages"][0]["content"], " \n");
    let reply = complete(
        &model,
        ctx,
        CallOptions::with_adapter(Local(Arc::default())),
    )
    .await
    .unwrap();
    let mut photo = parts(vec![picture("image/png", 1)]);
    photo.messages.push(reply.into());
    reject(&target(APIS[0], &["image"], false), photo, Unsupported).await;
}
