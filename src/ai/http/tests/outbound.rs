use super::*;
mod report;

#[tokio::test]
async fn requests_match_the_preview_and_bound_authentication_on_the_wire() {
    let catalog = Catalog::builtin().unwrap();
    let mut count = 0;
    for m in catalog.models() {
        let api = m.protocol();
        for streaming in [false, true] {
            let (adapter, peer) = server(m, "200 OK", tool_result(api, streaming));
            let mut ctx = Context::user("inspect");
            ctx.system = Some("policy".into());
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "inspect".into(),
                parameters: json!({"type":"object"}),
            });
            let caching = cache_retention(m);
            let gen_opts = Generation {
                cache_retention: caching,
                tool_choice: ToolChoice::Named("read".into()),
                ..Default::default()
            };
            let expected = adapter
                .prepare(Request {
                    model: m,
                    context: &ctx,
                    generation: &gen_opts,
                    streaming,
                    schema: None,
                })
                .unwrap();
            let capture = std::sync::Arc::new(Captured::default());
            let mut opts = CallOptions::with_adapter(adapter);
            opts.generation = gen_opts;
            opts.recorder = Some(capture.clone());
            let r = if streaming {
                stream(m, ctx, opts).await.unwrap().finish().await
            } else {
                complete(m, ctx, opts).await
            };
            assert_eq!(r.unwrap().stop, Stop::ToolUse);
            let (headers, body) = peer.join().unwrap();
            assert_eq!(capture.0.lock().unwrap().as_ref(), Some(&expected));
            assert_eq!(body, serde_json::to_vec(&expected["body"]).unwrap());
            assert!(!expected.to_string().contains("fAkE-TokEN"));
            let path = check_body(api, &expected["body"], caching);
            check_wire(m, path, streaming, &headers, &expected);
            count += 1;
        }
    }
    assert_eq!(count, 88);
}

fn cache_retention(m: &Model) -> Option<CacheRetention> {
    match m.protocol() {
        Chat => None,
        Anthropic if m.id().provider() == "anthropic" => Some(CacheRetention::Long),
        Responses
            if matches!(m.id().provider(), "dashscope" | "openai")
                && m.id().endpoint() != "coding-responses" =>
        {
            Some(CacheRetention::Long)
        }
        _ => Some(CacheRetention::Short),
    }
}

fn check_body(api: Protocol, b: &Value, caching: Option<CacheRetention>) -> &'static str {
    let long = caching == Some(CacheRetention::Long);
    match api {
        Chat => {
            assert_eq!(b["tool_choice"]["function"]["name"], "read");
            assert_eq!(
                b["messages"][0],
                json!({"role":"system","content":"policy"})
            );
            "/chat/completions"
        }
        Responses => {
            assert_eq!(b["tool_choice"]["name"], "read");
            assert_eq!(
                b["prompt_cache_retention"],
                if long { "24h" } else { "in-memory" }
            );
            assert_eq!(b["instructions"], "policy");
            assert_eq!(b["input"].as_array().unwrap().len(), 1);
            "/responses"
        }
        Anthropic => {
            assert_eq!(b["tool_choice"]["name"], "read");
            assert_eq!(
                b["messages"][0]["content"][0]["cache_control"]["ttl"],
                if long { "1h" } else { "5m" }
            );
            assert_eq!(b["system"], "policy");
            "/v1/messages"
        }
    }
}

fn check_wire(m: &Model, path: &str, streaming: bool, headers: &str, expected: &Value) {
    let base = url::Url::parse(m.base_url()).unwrap();
    let prefix = base.path().trim_end_matches('/');
    assert!(headers.starts_with(&format!("POST {prefix}{path} HTTP/")));
    let key = matches!(m.id().provider(), "anthropic" | "minimax");
    let auth = if key {
        "x-api-key: fAkE-TokEN"
    } else {
        "authorization: Bearer fAkE-TokEN"
    };
    assert_eq!(
        headers
            .lines()
            .filter(|s| s.starts_with("x-api-key:") || s.starts_with("authorization:"))
            .collect::<Vec<_>>(),
        [auth]
    );
    assert_eq!(headers.matches("fAkE-TokEN").count(), 1);
    let beta = header_values(headers, "anthropic-beta");
    if streaming && m.id().provider() == "anthropic" {
        assert_eq!(beta, ["fine-grained-tool-streaming-2025-05-14"]);
    } else {
        assert!(beta.is_empty());
    }
    for name in [
        "anthropic-version",
        "anthropic-beta",
        "OpenAI-Beta",
        "originator",
    ] {
        let declared = expected["headers"][name].as_str();
        assert_eq!(
            header_values(headers, &name.to_lowercase()),
            declared.into_iter().collect::<Vec<_>>()
        );
    }
}

#[tokio::test]
async fn structured_constraints_reach_every_supported_route() {
    let catalog = Catalog::builtin().unwrap();
    let source: Value = serde_json::from_str(include_str!("../../../../data/models.json")).unwrap();
    let schema = json!({"type":"object","required":["ok"],"properties":{"ok":{"type":"boolean"}},"additionalProperties":false});
    let mut count = 0;
    for m in catalog.models() {
        let answer = r#"{"ok":true}"#;
        let response = match m.protocol() {
            Chat => json!({"choices":[{"message":{"content":answer},"finish_reason":"stop"}]}),
            Responses => {
                json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":answer}]}]})
            }
            Anthropic => {
                assert!(!m.capabilities().structured_output);
                continue;
            }
        };
        let (adapter, peer) = server(m, "200 OK", response.to_string());
        let ctx = Context::user("verify");
        let preview = adapter
            .prepare(Request {
                model: m,
                context: &ctx,
                generation: &Generation::default(),
                streaming: false,
                schema: Some(&schema),
            })
            .unwrap();
        let answer =
            complete_structured(m, ctx, schema.clone(), CallOptions::with_adapter(adapter))
                .await
                .unwrap();
        assert_eq!(answer.value, json!({"ok":true}));
        let (_, bytes) = peer.join().unwrap();
        let b = &preview["body"];
        assert_eq!(bytes, serde_json::to_vec(b).unwrap());
        if m.protocol() == Responses {
            assert_eq!(b["text"]["format"]["type"], "json_schema");
            assert_eq!(b["text"]["format"]["strict"], true);
            assert_eq!(b["text"]["format"]["schema"], schema);
        } else if source["providers"][m.id().provider()]["endpoints"][m.id().endpoint()]["adapter"]
            ["strictSchema"]
            == false
        {
            assert_eq!(b["response_format"]["type"], "json_object");
            let instruction = &b["messages"][0];
            assert_eq!(instruction["role"], "system");
            assert!(
                instruction["content"]
                    .as_str()
                    .unwrap()
                    .contains(&schema.to_string())
            );
        } else {
            assert_eq!(b["response_format"]["type"], "json_schema");
            assert_eq!(b["response_format"]["json_schema"]["strict"], true);
            assert_eq!(b["response_format"]["json_schema"]["schema"], schema);
        }
        count += 1;
    }
    assert_eq!(count, 34);
}

#[tokio::test]
async fn message_stream_without_callable_tools_omits_the_feature_header() {
    let catalog = Catalog::builtin().unwrap();
    for m in catalog
        .models()
        .filter(|m| m.id().provider() == "anthropic")
    {
        for disabled in [false, true] {
            let wire=[
                json!({"type":"message_start","message":{}}),
                json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"ok"}}),
                json!({"type":"content_block_stop","index":0}),
                json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}}),
                json!({"type":"message_stop"}),
            ].iter().map(|v|format!("data: {v}\n\n")).collect();
            let (a, peer) = server(m, "200 OK", wire);
            let mut ctx = Context::user("hello");
            let mut opts = CallOptions::with_adapter(a);
            if disabled {
                ctx.tools.push(Tool {
                    name: "read".into(),
                    description: "read".into(),
                    parameters: json!({"type":"object"}),
                });
                opts.generation.tool_choice = ToolChoice::None;
            }
            let answer = stream(m, ctx, opts).await.unwrap().finish().await.unwrap();
            assert_eq!(answer.text, "ok");
            let (headers, body) = peer.join().unwrap();
            assert!(header_values(&headers, "anthropic-beta").is_empty());
            assert_eq!(header_values(&headers, "anthropic-version"), ["2023-06-01"]);
            let request: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(request["tools"].is_array(), disabled);
            assert_eq!(request["tool_choice"]["type"] == "none", disabled);
        }
    }
}

#[tokio::test]
async fn messages_structured_output_is_refused_before_record_or_send() {
    let catalog = Catalog::builtin().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut checked = 0;
    for model in catalog.models().filter(|m| m.protocol() == Anthropic) {
        let mut adapter = HttpAdapter::api_key(model, "synthetic").unwrap();
        adapter.endpoint = format!("http://{}/v1/messages", listener.local_addr().unwrap());
        let capture = std::sync::Arc::new(Captured::default());
        let mut options = CallOptions::with_adapter(adapter);
        options.timeout = Duration::from_secs(2);
        options.recorder = Some(capture.clone());
        let result = complete_structured(
            model,
            Context::user("summary"),
            json!({"type":"object"}),
            options,
        )
        .await;
        assert!(
            matches!(result, Err(CallError::Unsupported)),
            "{}",
            model.id()
        );
        assert!(capture.0.lock().unwrap().is_none());
        checked += 1;
    }
    assert_eq!(checked, 10);
    listener.set_nonblocking(true).unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[derive(Default)]
struct Outcomes {
    prepared: Mutex<Vec<String>>,
    finished: Mutex<Vec<(String, Result<Stop, CallError>)>>,
}

#[async_trait::async_trait]
impl Recorder for Outcomes {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.prepared.lock().unwrap().push(p.call_id.into());
        Ok(())
    }

    fn finished(&self, outcome: Outcome<'_>) {
        self.finished
            .lock()
            .unwrap()
            .push((outcome.call_id.into(), outcome.result));
    }
}

#[tokio::test]
async fn tool_candidate_needs_a_terminal_frame_and_has_one_outcome() {
    for api in [Chat, Responses, Anthropic] {
        let m = model(api);
        for interrupted in [true, false] {
            let mut wire = tool_result(api, true);
            if interrupted {
                let proposal = if api == Anthropic { 1 } else { 0 };
                let (boundary, delimiter) = wire.match_indices("\r\n\r\n").nth(proposal).unwrap();
                wire.truncate(boundary + delimiter.len());
            }
            let (adapter, peer) = server(&m, "200 OK", wire);
            let audit = std::sync::Arc::new(Outcomes::default());
            let mut opts = CallOptions::with_adapter(adapter);
            opts.recorder = Some(audit.clone());
            let mut ctx = Context::user("inspect");
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "read".into(),
                parameters: json!({"type":"object"}),
            });
            let mut pending = stream(&m, ctx, opts).await.unwrap();
            let mut proposals = 0;
            while let Some(event) = pending.next().await {
                if matches!(event, Event::ToolStarted { .. }) {
                    proposals += 1;
                }
            }
            let reply = pending.finish().await;
            peer.join().unwrap();
            assert_eq!(proposals, 1);
            let expected = if interrupted {
                Err(CallError::Protocol)
            } else {
                Ok(Stop::ToolUse)
            };
            if let Ok(answer) = &reply {
                assert_eq!(answer.calls.len(), 1);
                assert_eq!(answer.calls[0].arguments, json!({"path":"说明.txt"}));
            }
            assert_eq!(reply.map(|answer| answer.stop), expected);
            let ids = audit.prepared.lock().unwrap();
            assert_eq!(ids.len(), 1);
            assert_eq!(
                *audit.finished.lock().unwrap(),
                [(ids[0].clone(), expected)]
            );
        }
    }
}

#[tokio::test]
async fn successful_transport_does_not_validate_a_structured_report() {
    let wrong = r#"{"ok":"yes"}"#;
    let schema = json!({"type":"object","required":["ok"],"properties":{"ok":{"type":"boolean"}},"additionalProperties":false});
    for (api, body) in [
        (
            Chat,
            json!({"choices":[{"message":{"content":wrong},"finish_reason":"stop"}]}),
        ),
        (
            Responses,
            json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":wrong}]}]}),
        ),
    ] {
        let m = model(api);
        let (adapter, peer) = server(&m, "200 OK", body.to_string());
        let audit = std::sync::Arc::new(Outcomes::default());
        let mut opts = CallOptions::with_adapter(adapter);
        opts.recorder = Some(audit.clone());
        let result = complete_structured(&m, Context::user("verify"), schema.clone(), opts).await;
        assert!(matches!(result, Err(CallError::InvalidOutput)));
        peer.join().unwrap();
        let ids = audit.prepared.lock().unwrap();
        assert_eq!(ids.len(), 1);
        assert_eq!(
            *audit.finished.lock().unwrap(),
            [(ids[0].clone(), Err(CallError::InvalidOutput))]
        );
    }
}
