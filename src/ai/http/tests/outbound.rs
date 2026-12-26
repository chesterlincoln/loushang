use super::*;

fn values<'a>(headers: &'a str, key: &str) -> Vec<&'a str> {
    headers
        .lines()
        .filter_map(|line| line.split_once(": "))
        .filter_map(|(k, v)| (key == k).then_some(v))
        .collect()
}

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
            let caching = match api {
                Chat => None,
                Anthropic if m.id().provider() == "anthropic" => Some(CacheRetention::Long),
                Responses
                    if matches!(m.id().provider(), "dashscope" | "openai")
                        && m.id().endpoint() != "coding-responses" =>
                {
                    Some(CacheRetention::Long)
                }
                _ => Some(CacheRetention::Short),
            };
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
            let b = &expected["body"];
            let long = caching == Some(CacheRetention::Long);
            let path = match api {
                Chat => {
                    assert_eq!(b["tool_choice"]["function"]["name"], "read");
                    assert_eq!(
                        expected["body"]["messages"][0],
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
                    assert_eq!(expected["body"]["instructions"], "policy");
                    assert_eq!(expected["body"]["input"].as_array().unwrap().len(), 1);
                    "/responses"
                }
                Anthropic => {
                    assert_eq!(b["tool_choice"]["name"], "read");
                    assert_eq!(
                        b["messages"][0]["content"][0]["cache_control"]["ttl"],
                        if long { "1h" } else { "5m" }
                    );
                    assert_eq!(expected["body"]["system"], "policy");
                    "/v1/messages"
                }
            };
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
            let beta = values(&headers, "anthropic-beta");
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
                    values(&headers, &name.to_lowercase()),
                    declared.into_iter().collect::<Vec<_>>()
                );
            }
            count += 1;
        }
    }
    assert_eq!(count, 88);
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
            assert!(values(&headers, "anthropic-beta").is_empty());
            assert_eq!(values(&headers, "anthropic-version"), ["2023-06-01"]);
            let request: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(request["tools"].is_array(), disabled);
            assert_eq!(request["tool_choice"]["type"] == "none", disabled);
        }
    }
}
