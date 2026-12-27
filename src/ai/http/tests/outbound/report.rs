//! Synthetic opt-in routes. Never enable a capability on a product binding.
use super::*;
use std::sync::{Arc, atomic::Ordering::SeqCst};

const REPORT: &str = r#"{"passed":false}"#;

fn binding(api: Protocol) -> Model {
    let mut source: Value =
        serde_json::from_str(include_str!("../../../../../data/lab.json")).unwrap();
    let route = &mut source["bindings"][0];
    route["baseUrl"] = json!("https://inference.example.org");
    route["protocol"] = json!(api.to_string());
    let caps = &mut route["capabilities"];
    caps["structuredOutput"] = json!(true);
    caps["reasoning"] = json!(true);
    caps["reasoningEfforts"] = json!(["high"]);
    Catalog::from_json(&source.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn schema() -> Value {
    json!({
        "type":"object", "required":["passed"], "additionalProperties":false,
        "properties":{"passed":{"type":"boolean"}}
    })
}

fn messages(text: &str, stop: &str) -> Value {
    json!({"content":[{"type":"text","text":text}],"stop_reason":stop})
}

fn answer(api: Protocol) -> Value {
    match api {
        Chat => json!({"choices":[{"message":{"content":REPORT},"finish_reason":"stop"}]}),
        Responses => {
            json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":REPORT}]}]})
        }
        Anthropic => messages(REPORT, "end_turn"),
    }
}

fn question() -> Context {
    let mut ctx = Context::user("verify");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "inspect".into(),
        parameters: json!({"type":"object"}),
    });
    ctx
}

async fn deliver(model: &Model, generation: &Generation, constraint: Option<Value>) -> Value {
    let ctx = question();
    let request = || Request {
        model,
        context: &ctx,
        generation,
        streaming: false,
        schema: constraint.as_ref(),
    };
    let control = HttpAdapter::preflight(request()).unwrap();
    assert_eq!(
        control,
        model.resolve_reasoning(&generation.reasoning).unwrap()
    );
    let (adapter, peer) = server(model, "200 OK", answer(model.protocol()).to_string());
    let expected = adapter.prepare(request()).unwrap();
    let record = Arc::new(Captured::default());
    let mut options = CallOptions::with_adapter(adapter);
    options.recorder = Some(record.clone());
    options.generation = generation.clone();
    let reply = if let Some(schema) = constraint {
        let report = complete_structured(model, ctx, schema, options)
            .await
            .unwrap();
        assert_eq!(report.value, json!({"passed":false}));
        report.reply
    } else {
        complete(model, ctx, options).await.unwrap()
    };
    assert_eq!(reply.origin(), (model.id(), model.protocol()));
    assert_eq!(reply.text, REPORT);
    assert_eq!(reply.stop, Stop::Complete);
    let (headers, bytes) = peer.join().unwrap();
    check_request_line_and_auth(model.protocol(), model, &headers);
    assert!(header_values(&headers, "anthropic-beta").is_empty());
    if model.protocol() == Anthropic {
        assert_eq!(header_values(&headers, "anthropic-version"), ["2023-06-01"]);
    }
    assert_eq!(record.0.lock().unwrap().as_ref(), Some(&expected));
    assert!(!expected.to_string().contains("fAkE-TokEN"));
    assert_eq!(bytes, serde_json::to_vec(&expected["body"]).unwrap());
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn ordinary_and_structured_requests_differ_only_by_format() {
    for api in [Chat, Responses, Anthropic] {
        let model = binding(api);
        let g = Generation::default();
        let ordinary = deliver(&model, &g, None).await;
        let mut structured = deliver(&model, &g, Some(schema())).await;
        assert_eq!(ordinary["model"], model.upstream_id());
        assert_eq!(ordinary["stream"], false);
        let question = match api {
            Chat => &ordinary["messages"][0]["content"],
            Responses => &ordinary["input"][0]["content"],
            Anthropic => &ordinary["messages"][0]["content"][0]["text"],
        };
        assert_eq!(question, "verify");
        for key in ["response_format", "text", "output_config", "output_format"] {
            assert!(ordinary.get(key).is_none(), "{api} {key}");
        }
        let (key, format) = match api {
            Chat => (
                "response_format",
                json!({"type":"json_schema","json_schema":{"name":"answer","strict":true,"schema":schema()}}),
            ),
            Responses => (
                "text",
                json!({"format":{"type":"json_schema","name":"answer","strict":true,"schema":schema()}}),
            ),
            Anthropic => (
                "output_config",
                json!({"format":{"type":"json_schema","schema":schema()}}),
            ),
        };
        assert_eq!(
            structured.as_object_mut().unwrap().remove(key),
            Some(format)
        );
        assert_eq!(structured, ordinary);
    }
}

#[tokio::test]
async fn messages_format_coexists_with_reasoning_tools_and_cache() {
    let model = binding(Anthropic);
    let g = Generation {
        reasoning: Reasoning::Effort("high".into()),
        cache_retention: Some(CacheRetention::Short),
        ..Generation::default()
    };
    let ordinary = deliver(&model, &g, None).await;
    let mut structured = deliver(&model, &g, Some(schema())).await;
    assert_eq!(ordinary["output_config"], json!({"effort":"high"}));
    assert!(ordinary.get("output_format").is_none());
    assert_eq!(ordinary["thinking"]["type"], "adaptive");
    assert_eq!(ordinary["tools"][0]["name"], "read");
    let block = &ordinary["messages"][0]["content"][0];
    assert_eq!(block["text"], "verify");
    assert_eq!(block["cache_control"]["ttl"], "5m");
    let config = structured["output_config"].as_object_mut().unwrap();
    assert_eq!(
        config.remove("format"),
        Some(json!({"type":"json_schema","schema":schema()}))
    );
    assert_eq!(structured, ordinary);
}

#[test]
fn messages_streaming_with_schema_is_still_unsupported() {
    let model = binding(Anthropic);
    let adapter = HttpAdapter::api_key(&model, "offline").unwrap();
    let ctx = question();
    let constraint = schema();
    let g = Generation::default();
    let request = || Request {
        model: &model,
        context: &ctx,
        generation: &g,
        streaming: true,
        schema: Some(&constraint),
    };
    request().preflight().unwrap();
    assert_eq!(
        HttpAdapter::preflight(request()),
        Err(CallError::Unsupported)
    );
    assert_eq!(adapter.prepare(request()), Err(CallError::Unsupported));
}

fn local(model: &Model, listener: &TcpListener) -> HttpAdapter {
    let mut http = HttpAdapter::api_key(model, "offline").unwrap();
    http.endpoint = format!("http://{}/v1/messages", listener.local_addr().unwrap());
    http
}

fn assert_idle(listener: &TcpListener) {
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[tokio::test]
async fn format_counts_towards_the_final_body_limit_before_recording() {
    let model = binding(Anthropic);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let http = local(&model, &listener);
    let executions = http.probe.executions.clone();
    let g = Generation::default();
    let ctx = Context::user("x".repeat(16 * 1024 * 1024 - 1024));
    let mut constraint = schema();
    constraint["description"] = json!("a".repeat(2048));
    let request = |schema| Request {
        model: &model,
        context: &ctx,
        generation: &g,
        streaming: false,
        schema,
    };
    HttpAdapter::preflight(request(None)).unwrap();
    request(Some(&constraint)).preflight().unwrap();
    assert_eq!(
        HttpAdapter::preflight(request(Some(&constraint))),
        Err(CallError::Limit)
    );
    let record = Arc::new(Captured::default());
    let mut options = CallOptions::with_adapter(http);
    options.timeout = peer::WAIT;
    options.recorder = Some(record.clone());
    let result = complete_structured(&model, ctx, constraint, options).await;
    assert_eq!(result.err(), Some(CallError::Limit));
    assert!(record.0.lock().unwrap().is_none());
    assert_eq!(executions.load(SeqCst), 0);
    assert_idle(&listener);
}

#[tokio::test]
async fn authorization_denied_before_preparation_or_after_recording_never_submits() {
    let model = binding(Anthropic);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    for allow_prepare in [false, true] {
        let http = local(&model, &listener);
        let executions = http.probe.executions.clone();
        let record = Arc::new(Captured::default());
        let observed = record.clone();
        let authorized = http
            .with_authorization("offline", move |_, _, _| {
                allow_prepare && observed.0.lock().unwrap().is_none()
            })
            .unwrap();
        let mut options = CallOptions::with_adapter(authorized);
        options.recorder = Some(record.clone());
        options.timeout = peer::WAIT;
        let result = complete_structured(&model, question(), schema(), options).await;
        assert_eq!(result.err(), Some(CallError::Authentication));
        assert_eq!(record.0.lock().unwrap().is_some(), allow_prepare);
        assert_eq!(executions.load(SeqCst), 0);
        assert_idle(&listener);
    }
}

#[tokio::test]
async fn rejection_or_bad_reply_is_final_until_a_new_call() {
    let model = binding(Anthropic);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let http = local(&model, &listener);
    let executions = http.probe.executions.clone();
    listener.set_nonblocking(true).unwrap();
    let listener = tokio::net::TcpListener::from_std(listener).unwrap();
    let mut options = CallOptions::with_adapter(http);
    options.max_attempts = 2;
    options.timeout = peer::WAIT;
    let cases = [
        ("400 Bad Request", json!({}), Err(CallError::InvalidInput)),
        ("200 OK", messages(REPORT, "refusal"), Err(Invalid)),
        ("200 OK", messages(REPORT, "unknown"), Err(Invalid)),
        (
            "200 OK",
            messages(REPORT, "max_tokens"),
            Err(CallError::Truncated),
        ),
        (
            "200 OK",
            messages(r#"{"passed":"false"}"#, "end_turn"),
            Err(CallError::InvalidOutput),
        ),
        (
            "200 OK",
            messages("{}", "end_turn"),
            Err(CallError::InvalidOutput),
        ),
        (
            "200 OK",
            messages(r#"{"passed":true,"passed":false}"#, "end_turn"),
            Err(CallError::InvalidOutput),
        ),
        (
            "200 OK",
            tool_result(Anthropic, false).parse().unwrap(),
            Err(CallError::InvalidOutput),
        ),
        ("200 OK", answer(Anthropic), Ok(false)),
    ];
    for (index, (status, response, expected)) in cases.into_iter().enumerate() {
        let audit = Arc::new(Outcomes::default());
        options.recorder = Some(audit.clone());
        let wire = response.to_string();
        let (report, (_, bytes)) = tokio::join!(
            complete_structured(&model, question(), schema(), options.clone()),
            peer::serve(&listener, status, &wire)
        );
        assert_eq!(
            report.map(|r| r.value["passed"].as_bool().unwrap()),
            expected
        );
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["output_config"]["format"]["schema"], schema());
        assert_eq!(executions.load(SeqCst), index + 1);
        let ids = audit.prepared.lock().unwrap();
        assert_eq!(ids.len(), 1);
        assert_eq!(
            *audit.finished.lock().unwrap(),
            [(ids[0].clone(), expected.map(|_| Stop::Complete))]
        );
    }
}
