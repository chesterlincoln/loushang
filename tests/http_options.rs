use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};

fn inspect(
    model: &Model,
    context: &Context,
    g: &Generation,
) -> Result<ResolvedReasoning, CallError> {
    HttpAdapter::preflight(Request {
        model,
        context,
        generation: g,
        streaming: false,
        schema: None,
    })
}

// Run the real HTTP encoder through complete, replacing only network delivery.
struct Capture {
    http: HttpAdapter,
    sent: Arc<OnceLock<Value>>,
}

#[async_trait::async_trait]
impl Adapter for Capture {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.http.prepare(r)
    }

    async fn send(&self, request: &Value, out: &Output) -> Result<(), CallError> {
        assert!(self.sent.set(request["body"].clone()).is_ok());
        reply(out, "ok").await
    }
}

async fn reply(out: &Output, text: &str) -> Result<(), CallError> {
    out.emit(Part::Text(text.into())).await?;
    out.emit(Part::End(Stop::Complete)).await
}

async fn deliver(
    model: &Model,
    context: Context,
    generation: Generation,
) -> Result<Value, CallError> {
    let sent = Arc::new(OnceLock::new());
    let mut opts = CallOptions::with_adapter(Capture {
        http: HttpAdapter::api_key(model, "offline")?,
        sent: sent.clone(),
    });
    opts.generation = generation;
    let result = complete(model, context, opts).await;
    assert_eq!(sent.get().is_some(), result.is_ok());
    let sent = Arc::into_inner(sent).expect("capture still in use");
    assert_eq!(result?.text, "ok");
    Ok(sent.into_inner().unwrap())
}

#[tokio::test]
async fn protocol_only_refusals_hold_even_without_preview() {
    let catalog = Catalog::builtin().unwrap();
    let context = Context::user("why?");
    for (id, g) in [
        (
            "dashscope/qwen3.7-plus",
            Generation {
                reasoning: Reasoning::Disabled,
                ..Default::default()
            },
        ),
        (
            "tencent-hunyuan/hy4",
            Generation {
                cache_key: Some("project".into()),
                ..Default::default()
            },
        ),
        (
            "minimax/MiniMax-M3",
            Generation {
                cache_retention: Some(CacheRetention::Long),
                ..Default::default()
            },
        ),
    ] {
        let model = catalog.resolve(id).unwrap();
        assert_eq!(
            deliver(model, context.clone(), g.clone()).await,
            Err(CallError::Unsupported)
        );
        assert_eq!(inspect(model, &context, &g), Err(CallError::Unsupported));
    }

    // The same explicit Off succeeds here. Keep the selection after prior refusals.
    let model = catalog.resolve("dashscope/qwen4-max").unwrap();
    let g = Generation {
        reasoning: Reasoning::Disabled,
        temperature: Some(0.0),
        cache_key: Some("project".into()),
        cache_retention: Some(CacheRetention::Long),
        ..Default::default()
    };
    assert_eq!(
        inspect(model, &context, &g),
        Ok(ResolvedReasoning::Disabled)
    );
    let body = deliver(model, context, g).await.unwrap();
    assert_eq!(body["reasoning"]["effort"], "none");
    assert_eq!(body["temperature"], 0.0);
    assert_eq!(body["prompt_cache_key"], "project");
    assert_eq!(body["prompt_cache_retention"], "24h");
}

#[tokio::test]
async fn unencoded_default_is_not_a_sent_effort() {
    let mut doc: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    let route = &mut doc["bindings"][0];
    route["protocol"] = json!("anthropic-messages");
    route["capabilities"]["reasoning"] = json!(true);
    route["capabilities"]["reasoningEfforts"] = json!(["high"]);
    route["capabilities"]["attachment"] = json!(true);
    route["defaults"] = json!({"reasoningEffort":"high"});
    let catalog = Catalog::from_json(&doc.to_string()).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let context = Context {
        messages: vec![Message::UserContent(vec![Content::Attachment {
            media_type: "text/plain".into(),
            bytes: b"abc".to_vec(),
        }])],
        ..Default::default()
    };
    let mut g = Generation {
        cache_retention: Some(CacheRetention::Short),
        ..Default::default()
    };
    let high = ResolvedReasoning::Enabled {
        effort: Some("high".into()),
    };
    assert_eq!(model.resolve_reasoning(&g.reasoning), Ok(high.clone()));
    assert_eq!(
        inspect(model, &context, &g),
        Ok(ResolvedReasoning::ProviderDefault)
    );
    let body = deliver(model, context.clone(), g.clone()).await.unwrap();
    assert!(body.get("thinking").is_none() && body.get("output_config").is_none());
    let file = &body["messages"][0]["content"][0];
    assert_eq!(file["source"]["data"], "YWJj");
    assert_eq!(file["cache_control"]["ttl"], "5m");

    g.reasoning = Reasoning::Enabled;
    assert_eq!(inspect(model, &context, &g), Ok(high));
    let body = deliver(model, context, g).await.unwrap();
    assert_eq!(body["output_config"]["effort"], "high");
}

#[tokio::test]
async fn same_input_keeps_native_effort_when_switching_protocols() {
    let catalog = Catalog::builtin().unwrap();
    let context = Context::user("why?");
    let g = Generation {
        reasoning: Reasoning::Effort("low".into()),
        ..Default::default()
    };
    for (id, path) in [
        ("deepseek/deepseek-v4-pro", "/reasoning_effort"),
        ("dashscope/qwen4-max", "/reasoning/effort"),
        ("anthropic/claude-haiku-5-5", "/output_config/effort"),
    ] {
        let model = catalog.resolve(id).unwrap();
        assert_eq!(
            inspect(model, &context, &g),
            Ok(ResolvedReasoning::Enabled {
                effort: Some("low".into())
            })
        );
        let body = deliver(model, context.clone(), g.clone()).await.unwrap();
        assert_eq!(body.pointer(path).and_then(Value::as_str), Some("low"));
    }
}

struct Never;

#[async_trait::async_trait]
impl Adapter for Never {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        panic!("common checks must precede preparation")
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("unexpected send")
    }
}

async fn refused(model: &Model, context: Context, g: Generation, why: CallError) {
    assert_eq!(inspect(model, &context, &g), Err(why.clone()));
    let mut opts = CallOptions::with_adapter(Never);
    opts.generation = g;
    assert_eq!(complete(model, context, opts).await.unwrap_err(), why);
}

#[tokio::test]
async fn model_constraints_reject_before_any_adapter() {
    use CallError::{InvalidInput, Limit, Unsupported};
    let catalog = Catalog::builtin().unwrap();
    let chat = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let vision = catalog.resolve("dashscope/qwen4-max").unwrap();
    let messages = catalog.resolve("anthropic/claude-haiku-5-5").unwrap();
    let text = Context::user("why?");
    let unsupported = Generation {
        reasoning: Reasoning::Effort("xhigh".into()),
        ..Default::default()
    };
    refused(chat, text.clone(), unsupported, Unsupported).await;
    let cold = Generation {
        temperature: Some(0.0),
        ..Default::default()
    };
    refused(messages, text.clone(), cold, Unsupported).await;
    let blank = Generation {
        cache_key: Some(" ".into()),
        ..Default::default()
    };
    refused(vision, text.clone(), blank, InvalidInput).await;
    let excessive = Generation {
        max_output_tokens: Some(262145),
        ..Default::default()
    };
    refused(vision, text, excessive, InvalidInput).await;

    let media = |part| Context {
        messages: vec![Message::UserContent(vec![part])],
        ..Default::default()
    };
    let image = |n| {
        media(Content::Image {
            media_type: "image/png".into(),
            bytes: vec![1; n],
        })
    };
    refused(chat, image(1), Generation::default(), Unsupported).await;
    let body = deliver(vision, image(1), Generation::default())
        .await
        .unwrap();
    assert_eq!(
        body["input"][0]["content"][0]["image_url"],
        "data:image/png;base64,AQ=="
    );
    refused(
        vision,
        image(8 * 1024 * 1024 + 1),
        Generation::default(),
        Limit,
    )
    .await;
    let file = media(Content::Attachment {
        media_type: "text/plain".into(),
        bytes: b"abc".to_vec(),
    });
    refused(vision, file, Generation::default(), Unsupported).await;
}

#[tokio::test]
async fn missing_output_limit_uses_the_window_as_numeric_ceiling() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let context = Context::user("why?");
    let tokens = |count| Generation {
        max_output_tokens: Some(count),
        ..Default::default()
    };
    refused(
        model,
        context.clone(),
        tokens(8193),
        CallError::InvalidInput,
    )
    .await;
    assert_eq!(
        inspect(model, &context, &tokens(8192)),
        Ok(ResolvedReasoning::ProviderDefault)
    );
    let body = deliver(model, context, tokens(8192)).await.unwrap();
    assert_eq!(body["max_tokens"], 8192);
}

#[tokio::test]
async fn switch_only_does_not_guess_a_strength() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let context = Context::user("why?");
    let g = Generation {
        reasoning: Reasoning::Enabled,
        ..Default::default()
    };
    assert_eq!(
        inspect(model, &context, &g),
        Ok(ResolvedReasoning::Enabled { effort: None })
    );
    let body = deliver(model, context, g).await.unwrap();
    assert_eq!(body["thinking"]["type"], "enabled");
    assert!(body.get("reasoning_effort").is_none());
}

struct LocalCache;

#[async_trait::async_trait]
impl Adapter for LocalCache {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({ "scope": r.generation.cache_key }))
    }

    async fn send(&self, request: &Value, out: &Output) -> Result<(), CallError> {
        assert_eq!(request["scope"], "workspace");
        reply(out, "cached").await
    }
}

#[tokio::test]
async fn http_cache_policy_does_not_constrain_custom_adapters() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    let context = Context::user("why?");
    let mut options = CallOptions::with_adapter(LocalCache);
    options.generation.cache_key = Some("workspace".into());
    assert_eq!(
        inspect(model, &context, &options.generation),
        Err(CallError::Unsupported)
    );
    let reply = complete(model, context, options).await.unwrap();
    assert_eq!(reply.text, "cached");
}

#[tokio::test]
async fn escaped_text_can_exceed_the_http_budget_after_common_checks_pass() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("dashscope/qwen4-max").unwrap();
    // Each NUL becomes six ASCII bytes in JSON. 3 MiB expands past 16 MiB.
    let context = Context::user("\0".repeat(3 * 1024 * 1024));
    let generation = Generation::default();
    let request = Request {
        model,
        context: &context,
        generation: &generation,
        streaming: false,
        schema: None,
    };
    assert_eq!(request.preflight(), Ok(()));
    assert_eq!(HttpAdapter::preflight(request), Err(CallError::Limit));
    assert_eq!(
        deliver(model, context, generation).await,
        Err(CallError::Limit)
    );
}
