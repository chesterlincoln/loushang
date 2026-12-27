use super::*;

#[tokio::test]
async fn chat_rejects_messages_terminal() {
    let frame = json!({"choices":[{"delta":{"content":"hi"},"finish_reason":"end_turn"}]});
    assert_eq!(read_wire(Chat, vec![frame], true).await, Err(Invalid));
}

fn messages(reason: &str) -> Vec<Value> {
    vec![
        json!({"type":"message_start","message":{}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"hi"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":reason}}),
        json!({"type":"message_stop"}),
    ]
}
#[tokio::test]
async fn messages_rejects_chat_terminal() {
    assert_eq!(
        read_wire(Anthropic, messages("stop"), false).await,
        Err(Invalid)
    );
}

fn chat_frames() -> Vec<Value> {
    vec![
        json!({"id":"r","choices":[{"index":0,"delta":{"content":"a"}}]}),
        json!({"id":"r","choices":[{"index":0,"delta":{"content":"b"},"finish_reason":"stop"}]}),
    ]
}
#[tokio::test]
async fn choice_cannot_change_between_frames() {
    let mut frames = chat_frames();
    frames[1]["choices"][0]["index"] = json!(1);
    assert_eq!(read_wire(Chat, frames, true).await, Err(Invalid));
}
#[tokio::test]
async fn chat_id_cannot_change_between_frames() {
    let mut frames = chat_frames();
    frames[1]["id"] = json!("r2");
    assert_eq!(read_wire(Chat, frames, true).await, Err(Invalid));
}
#[tokio::test]
async fn invalid_message_start_cannot_be_ignored() {
    let mut frames = messages("end_turn");
    frames[0]["message"] = json!("broken");
    assert_eq!(read_wire(Anthropic, frames, false).await, Err(Invalid));
}

#[tokio::test]
async fn usage_events_correct_gross_input_after_cache_arrives() {
    let m = model(Chat);
    let mut frames = chat_frames();
    frames.push(json!({"id":"r","choices":[],"usage":{"prompt_tokens":100}}));
    frames.push(
        json!({"id":"r","choices":[],"usage":{"prompt_tokens_details":{"cached_tokens":40}}}),
    );
    let mut data: String = frames.iter().map(|v| format!("data: {v}\n\n")).collect();
    data.push_str("data: [DONE]\n\n");
    let (a, peer) = server(&m, "200 OK", data);
    let mut r = stream(&m, Context::user("hi"), CallOptions::with_adapter(a))
        .await
        .unwrap();
    let mut observed = vec![];
    while let Some(e) = r.next().await {
        if let Event::Usage(u) = e {
            observed.push((u.input, u.cache_read));
        }
    }
    let answer = r.finish().await.unwrap();
    peer.join().unwrap();
    assert_eq!(observed, [(Some(100), None), (Some(60), Some(40))]);
    assert_eq!((answer.usage.input, answer.usage.cache_read), observed[1]);
}

#[tokio::test]
async fn malformed_starts_cannot_hide_content_or_a_previous_error() {
    for value in [
        json!({"role":"user"}),
        json!({"content":[{"type":"text","text":"ignored"}]}),
        json!({"stop_reason":"end_turn"}),
        json!({"error":{"message":"failed"}}),
        json!({"id":""}),
        json!({"type":"delta"}),
    ] {
        let mut frames = messages("end_turn");
        frames[0]["message"] = value;
        assert_eq!(read_wire(Anthropic, frames, false).await, Err(Invalid));
    }
}
#[tokio::test]
async fn allowed_terminal_reasons_have_distinct_stops() {
    for (api, reason, stop) in [
        (Chat, "length", Stop::Length),
        (Chat, "stop", Stop::Complete),
        (Anthropic, "end_turn", Stop::Complete),
        (Anthropic, "stop_sequence", Stop::Complete),
        (Anthropic, "max_tokens", Stop::Length),
    ] {
        let frames = if api == Chat {
            vec![
                json!({"choices":[{"index":0,"delta":{"role":"assistant","content":"hi"},"finish_reason":reason}]}),
            ]
        } else {
            messages(reason)
        };
        let r = read_wire(api, frames, true).await.unwrap();
        assert_eq!((r.stop, r.text.as_str()), (stop, "hi"));
    }
}
#[tokio::test]
async fn missing_text_and_extra_metadata_on_messages_are_errors() {
    for (n, field, value) in [
        (1, "content_block", json!({"type":"text"})),
        (4, "message", json!({"error":"ignored"})),
        (4, "delta", json!({"stop_reason":"tool_use"})),
        (3, "content_block", json!({"type":"text","text":"extra"})),
    ] {
        let mut frames = messages("end_turn");
        frames[n][field] = value;
        assert_eq!(read_wire(Anthropic, frames, false).await, Err(Invalid));
    }
}

#[tokio::test]
async fn chat_cannot_change_tool_kind_or_role() {
    for patch in [
        json!({"role":"user"}),
        json!({"refusal":"no"}),
        json!({"function_call":{"name":"read"}}),
        json!({"tool_calls":[{"index":0,"id":"c","type":"different","function":{"name":"read","arguments":r#"{"n":1}"#}}]}),
    ] {
        let reason = if patch["tool_calls"].is_null() {
            "stop"
        } else {
            "tool_calls"
        };
        let frame = json!({"choices":[{"delta":patch,"finish_reason":reason}]});
        assert_eq!(read_wire(Chat, vec![frame], true).await, Err(Invalid));
    }
}

async fn full(api: Protocol, body: Value) -> Result<Reply, CallError> {
    let m = model(api);
    let (a, peer) = server(&m, "200 OK", body.to_string());
    let r = complete(&m, Context::user("answer"), CallOptions::with_adapter(a)).await;
    peer.join().unwrap();
    r
}
#[tokio::test]
async fn full_respects_stop_and_single_candidate() {
    for reason in ["end_turn", "max_tokens", "tool_use", "unsupported"] {
        assert_eq!(
            full(
                Chat,
                json!({"choices":[{"message":{"content":"hi"},"finish_reason":reason}]})
            )
            .await,
            Err(Invalid)
        );
    }
    for reason in ["stop", "length", "tool_calls", "refusal"] {
        assert_eq!(
            full(
                Anthropic,
                json!({"content":[{"type":"text","text":"hi"}],"stop_reason":reason})
            )
            .await,
            Err(Invalid)
        );
    }
    for bad in [json!(2), json!(-1), json!("0"), json!(0.0), Value::Null] {
        assert_eq!(
            full(
                Chat,
                json!({"choices":[{"index":bad,"message":{"content":"hi"},"finish_reason":"stop"}]})
            )
            .await,
            Err(Invalid)
        );
    }
    assert_eq!(full(Chat,json!({"choices":[{"message":{"role":"assistant","content":"short"},"finish_reason":"length"}]})).await.unwrap().stop,Stop::Length);
    assert_eq!(full(Anthropic,json!({"type":"message","role":"assistant","content":[{"type":"text","text":"short"}],"stop_reason":"max_tokens"})).await.unwrap().stop,Stop::Length);
}

fn corrupt_usage(api: Protocol) -> Vec<Value> {
    let valid = match api {
        Chat => json!({"prompt_tokens":3}),
        Responses | Anthropic => json!({"output_tokens":4}),
    };
    let details = match api {
        Chat => "prompt_tokens_details",
        Anthropic => "cache_creation",
        Responses => "output_tokens_details",
    };
    let mut isolated = vec![];
    for key in ["error", "refusal", "stop_reason", "finish_reason"] {
        let mut at_root = valid.clone();
        at_root[key] = json!("unexpected");
        isolated.push(at_root);
        let mut in_details = valid.clone();
        in_details[details][key] = json!("unexpected");
        isolated.push(in_details);
    }
    isolated.into_iter().chain([
            json!({"prompt_tokens":3,"prompt_tokens_details":{"completion_tokens_details":{"error":"failed"}}}),
            json!({"prompt_tokens":100,"completion_tokens_details":{"cached_tokens":40}}),
            json!({"input_tokens":10,"output_tokens_details":{"cached_tokens":4}}),
            json!({"output_tokens":10,"cache_creation":{"input_tokens":3}}),
            json!({"prompt_tokens":3,"output_tokens":4,"error":"failed"}),
            json!({"prompt_tokens":3,"output_tokens":4,"stop_reason":"end_turn"}),
            json!({"prompt_tokens":3,"output_tokens":4,"refusal":"denied"}),
            json!({"prompt_tokens":3,"output_tokens":4,"finish_reason":"length"}),
            json!({"prompt_tokens":3,"output_tokens":4,"prompt_tokens_details":{"error":"failed"}}),
            json!({"prompt_tokens":3,"output_tokens":4,"completion_tokens_details":{"stop_reason":"length"}}),
        ]).collect()
}

fn tool_usage_wire(api: Protocol, update: Value) -> String {
    let source = tool_result(api, true);
    let mut replaced = 0;
    let mut wire = String::new();
    for chunk in source.split_terminator("\r\n\r\n") {
        let data = chunk.strip_prefix("data: ").unwrap();
        if data == "[DONE]" {
            wire.push_str(chunk);
        } else {
            let mut frame: Value = serde_json::from_str(data).unwrap();
            let target = if api == Responses {
                "/response/usage"
            } else {
                "/usage"
            };
            if let Some(usage) = frame.pointer_mut(target) {
                let original = if api == Chat {
                    json!({"completion_tokens":7})
                } else {
                    json!({"output_tokens":7})
                };
                assert_eq!(*usage, original);
                *usage = update.clone();
                replaced += 1;
            }
            wire.push_str(&format!("data: {frame}"));
        }
        wire.push_str("\r\n\r\n");
    }
    assert_eq!(replaced, 1);
    wire
}

fn prior_events(api: Protocol) -> (Vec<Event>, Usage) {
    let mut events = vec![];
    let mut known = Usage::default();
    if api == Anthropic {
        known.input = Some(11);
        events.push(Event::Usage(known.clone()));
    }
    let index = if api == Responses { 3 } else { 0 };
    events.push(Event::ToolStarted {
        index,
        id: "t".into(),
        name: "read".into(),
    });
    let args = json!({"path":"说明.txt"}).to_string();
    let fragments = if api == Chat {
        vec!["{", &args[1..]]
    } else {
        vec![args.as_str()]
    };
    for piece in fragments {
        events.push(Event::ToolFragment {
            index,
            arguments: piece.into(),
        });
    }
    (events, known)
}

async fn reject_tool_usage(api: Protocol, bad: Value) {
    let m = model(api);
    let mut ctx = Context::user("inspect");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "check".into(),
        parameters: json!({"type":"object"}),
    });
    let mut body: Value = serde_json::from_str(&tool_result(api, false)).unwrap();
    body["usage"] = bad.clone();
    let (a, peer) = server(&m, "200 OK", body.to_string());
    let answer = complete(&m, ctx.clone(), CallOptions::with_adapter(a)).await;
    peer.join().unwrap();
    assert_eq!(answer, Err(Invalid));

    let (a, peer) = server(&m, "200 OK", tool_usage_wire(api, bad));
    let mut events = stream(&m, ctx, CallOptions::with_adapter(a)).await.unwrap();
    let monitor = events.monitor();
    let (prefix, known) = prior_events(api);
    for expected in prefix {
        assert_eq!(events.next().await, Some(expected));
    }
    assert_eq!(events.next().await, None);
    assert_eq!(events.finish().await, Err(Invalid));
    peer.join().unwrap();
    assert_eq!(monitor.snapshot().usage, known);
}

#[tokio::test]
async fn corrupt_usage_cannot_publish_or_confirm_a_tool() {
    for api in [Chat, Anthropic, Responses] {
        let cases = corrupt_usage(api);
        assert_eq!(cases.len(), 18);
        for bad in cases {
            reject_tool_usage(api, bad).await;
        }
    }
}

#[tokio::test]
async fn stop_cannot_silently_discard_text_or_thinking() {
    for field in ["text", "thinking", "partial_json", "signature", "input"] {
        let mut frames = messages("end_turn");
        frames[3]["delta"][field] = json!("hidden");
        assert_eq!(
            read_wire(Anthropic, frames, false).await,
            Err(Invalid),
            "{field}"
        );
    }
}

#[tokio::test]
async fn empty_tool_input_requires_schema_acceptance() {
    for required in [false, true] {
        let m = model(Anthropic);
        let frames = [
            json!({"type":"message_start","message":{"content":[]}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"a","name":"read","input":{}}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"}}),
            json!({"type":"message_stop"}),
        ];
        let data = frames.iter().map(|v| format!("data: {v}\n\n")).collect();
        let (a, peer) = server(&m, "200 OK", data);
        let mut ctx = Context::user("read");
        let parameters = if required {
            json!({"type":"object","required":["n"]})
        } else {
            json!({"type":"object"})
        };
        ctx.tools.push(Tool {
            name: "read".into(),
            description: "read".into(),
            parameters,
        });
        let r = stream(&m, ctx, CallOptions::with_adapter(a))
            .await
            .unwrap()
            .finish()
            .await;
        peer.join().unwrap();
        if required {
            assert_eq!(r, Err(Invalid))
        } else {
            let calls = r.unwrap().calls;
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].arguments, json!({}));
        }
    }
}

#[tokio::test]
async fn counters_cannot_hide_inside_message_delta() {
    for (key, value) in [
        ("output_tokens", json!(9)),
        ("cache_creation", json!({"error":"failed"})),
    ] {
        let mut frames = messages("end_turn");
        frames[3]["delta"][key] = value;
        assert_eq!(
            read_wire(Anthropic, frames, false).await,
            Err(Invalid),
            "{key}"
        );
    }
}

#[tokio::test]
async fn protocol_keys_are_permitted_in_business_data() {
    let m = model(Anthropic);
    let mut ctx = Context::user("inspect");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "check".into(),
        parameters: json!({"type":"object"}),
    });
    let mut body: Value = serde_json::from_str(&tool_result(Anthropic, false)).unwrap();
    let payload = json!({"id":"b","name":"n","index":7,"role":"other","type":"input_json_delta","error":"details","cache_creation":{"refusal":true},"output_tokens":-1});
    body["content"][0]["input"] = payload.clone();
    body["usage"] = json!({"input_tokens":8,"cache_creation":{"ephemeral_1h_input_tokens":2},"cache_creation_input_tokens":2});
    let (a, peer) = server(&m, "200 OK", body.to_string());
    let r = complete(&m, ctx, CallOptions::with_adapter(a))
        .await
        .unwrap();
    peer.join().unwrap();
    assert_eq!(r.usage.cache_write, Some(2));
    assert_eq!(r.calls[0].arguments, payload);
}

#[tokio::test]
async fn contradictory_identity_and_wrong_delta_type_cannot_commit() {
    for (api, n, field) in [
        (Chat, 1, "id"),
        (Chat, 1, "name"),
        (Anthropic, 2, "id"),
        (Anthropic, 2, "name"),
        (Anthropic, 4, "type"),
    ] {
        let mut frames: Vec<Value> = tool_result(api, true)
            .lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .filter_map(|d| serde_json::from_str(d).ok())
            .collect();
        let object = if api == Chat {
            let tool = &mut frames[n]["choices"][0]["delta"]["tool_calls"][0];
            if field == "name" {
                tool
            } else {
                &mut tool["function"]
            }
        } else {
            &mut frames[n]["delta"]
        };
        object[field] = json!(if field == "type" {
            "input_json_delta"
        } else {
            "other"
        });
        let mut wire: String = frames
            .iter()
            .map(|frame| format!("data: {frame}\n\n"))
            .collect();
        if api == Chat {
            wire.push_str("data: [DONE]\n\n");
        }
        let m = model(api);
        let mut ctx = Context::user("inspect");
        ctx.tools.push(Tool {
            name: "read".into(),
            description: "read".into(),
            parameters: json!({"type":"object"}),
        });
        let (a, peer) = server(&m, "200 OK", wire);
        let pending = stream(&m, ctx.clone(), CallOptions::with_adapter(a))
            .await
            .unwrap();
        let monitor = pending.monitor();
        assert_eq!(pending.finish().await, Err(Invalid), "{api:?} {n} {field}");
        peer.join().unwrap();
        assert_eq!(
            monitor.snapshot().usage,
            Usage {
                input: (api == Anthropic).then_some(11),
                ..Usage::default()
            }
        );
        let mut body: Value = serde_json::from_str(&tool_result(api, false)).unwrap();
        if api == Chat {
            let tool = &mut body["choices"][0]["message"]["tool_calls"][0];
            if field == "name" {
                tool[field] = json!("other")
            } else {
                tool["function"][field] = json!("other")
            }
        } else {
            body["usage"][field] = json!("other");
        }
        let (a, peer) = server(&m, "200 OK", body.to_string());
        assert_eq!(
            complete(&m, ctx, CallOptions::with_adapter(a)).await,
            Err(Invalid)
        );
        peer.join().unwrap();
    }
}

#[tokio::test]
async fn truncation_preserves_text_but_discards_partial_arguments() {
    let chat = vec![
        json!({"choices":[{"delta":{"content":"hi","tool_calls":[{"index":0,"id":"a","function":{"name":"read","arguments":"{"}}]},"finish_reason":"length"}]}),
    ];
    let mut blocks = messages("max_tokens");
    blocks.splice(3..3,[
        json!({"type":"content_block_start","index":1,"content_block":{"type":"tool_use","id":"a","name":"read","input":{}}}),
        json!({"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{"}}),
        json!({"type":"content_block_stop","index":1}),
    ]);
    for (api, frames) in [(Chat, chat), (Anthropic, blocks)] {
        let r = read_wire(api, frames, true).await.unwrap();
        assert_eq!(r.stop, Stop::Length);
        assert_eq!(r.text, "hi");
        assert!(r.calls.is_empty());
    }
}

#[tokio::test]
async fn interleaved_text_blocks_preserve_arrival_order() {
    let mut frames = messages("end_turn");
    frames.splice(2..2,[
        json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":" B"}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":" A"}}),
        json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":" C"}}),
        json!({"type":"content_block_stop","index":1}),
    ]);
    assert_eq!(
        read_wire(Anthropic, frames, false).await.unwrap().text,
        "hi B A C"
    );
}

#[tokio::test]
async fn response_argument_receipts_cannot_switch_identity_or_replay() {
    let m = model(Responses);
    for event in ["delta", "done"] {
        for key in ["name", "call_id", "response_id"] {
            let mut receipt = if event == "delta" {
                json!({"type":"response.function_call_arguments.delta","output_index":0,"delta":"{}"})
            } else {
                json!({"type":"response.function_call_arguments.done","output_index":0,"arguments":"{}"})
            };
            receipt[key] = json!("different");
            let frames = [
                json!({"type":"response.output_item.added","response_id":"r","output_index":0,"item":{"type":"function_call","call_id":"t","name":"read"}}),
                receipt,
                json!({"type":"response.completed","response":{"status":"completed"}}),
            ];
            let wire = frames.iter().map(|v| format!("data: {v}\n\n")).collect();
            let (a, peer) = server(&m, "200 OK", wire);
            let mut ctx = Context::user("check");
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "read".into(),
                parameters: json!({"type":"object"}),
            });
            let mut opts = CallOptions::with_adapter(a);
            opts.max_attempts = 3;
            let mut pending = stream(&m, ctx, opts).await.unwrap();
            let view = pending.monitor();
            assert!(matches!(
                pending.next().await,
                Some(Event::ToolStarted { .. })
            ));
            assert_eq!(pending.next().await, None);
            assert_eq!(pending.finish().await, Err(Invalid));
            assert_eq!(view.snapshot().attempt, 1);
            peer.join().unwrap();
        }
    }
}

#[tokio::test]
async fn messages_keepalive_cannot_carry_an_unchecked_payload() {
    let mut legal = messages("end_turn");
    legal.insert(0, json!({"type":"ping","metadata":{"index":1}}));
    legal.insert(3, json!({"type":"ping"}));
    assert_eq!(read_wire(Anthropic, legal, false).await.unwrap().text, "hi");

    for misplaced in [
        json!({"type":"ping","message":{"usage":{"input_tokens":1}}}),
        json!({"type":"ping","index":0}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"more","signature":"bad"}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"hidden"}}),
        json!({"type":"unknown"}),
    ] {
        let mut frames = messages("end_turn");
        frames.insert(2, misplaced);
        assert_eq!(read_wire(Anthropic, frames, false).await, Err(Invalid));
    }
}

#[tokio::test]
async fn closed_message_index_is_reserved_until_the_stream_ends() {
    for index in [1, 0] {
        let mut frames = messages("end_turn");
        frames.insert(3, json!({"type":"content_block_start","index":index,"content_block":{"type":"text","text":" again"}}));
        frames.insert(4, json!({"type":"content_block_stop","index":index}));
        let reply = read_wire(Anthropic, frames, false).await;
        if index == 1 {
            assert_eq!(reply.unwrap().text, "hi again");
        } else {
            assert_eq!(reply, Err(Invalid));
        }
    }
}

#[tokio::test]
async fn unclosed_message_blocks_cannot_publish_stop_or_final_usage() {
    let mut frames = messages("end_turn");
    frames[3]["usage"] = json!({"output_tokens":5});
    assert_eq!(
        read_wire(Anthropic, frames.clone(), false)
            .await
            .unwrap()
            .usage
            .output,
        Some(5)
    );
    frames.remove(2);
    // Check message_delta and a direct message_stop separately.
    for _ in 0..2 {
        assert_eq!(
            observe(Anthropic, sse_data(&frames)).await,
            (vec![Event::Text("hi".into())], Err(Invalid))
        );
        frames.remove(2);
    }
}

#[tokio::test]
async fn messages_require_one_start_and_one_stop_reason_in_order() {
    let [begin, open, close, reason, end]: [Value; 5] = messages("end_turn").try_into().unwrap();
    for illegal in [
        vec![begin.clone(), begin.clone(), reason.clone(), end.clone()],
        vec![reason.clone(), end.clone()],
        vec![
            open.clone(),
            close.clone(),
            begin.clone(),
            reason.clone(),
            end.clone(),
        ],
    ] {
        assert_eq!(
            observe(Anthropic, sse_data(&illegal)).await,
            (vec![], Err(Invalid))
        );
    }
    for late in [vec![reason.clone()], vec![open, close]] {
        let mut frames = vec![begin.clone(), reason.clone()];
        frames.extend(late);
        frames.push(end.clone());
        assert_eq!(
            observe(Anthropic, sse_data(&frames)).await,
            (vec![], Err(Invalid))
        );
    }
}

#[tokio::test]
async fn complete_messages_validate_hidden_blocks_without_disclosing_them() {
    let body = json!({
        "content":[
            {"type":"redacted_thinking","data":"private"},
            {"type":"thinking","thinking":"plan","signature":"opaque"},
            {"type":"text","text":"answer"}
        ],
        "stop_reason":"end_turn"
    });
    let answer = full(Anthropic, body.clone()).await.unwrap();
    assert_eq!(answer.reasoning, "plan");
    assert_eq!(answer.text, "answer");
    for (index, field, value) in [
        (0, "data", json!(1)),
        (0, "type", json!("unknown")),
        (1, "signature", json!({})),
    ] {
        let mut invalid = body.clone();
        invalid["content"][index][field] = value;
        assert_eq!(full(Anthropic, invalid).await, Err(Invalid));
    }
}

#[tokio::test]
async fn initial_tool_input_is_published_once_and_seals_the_block() {
    let mut frames = messages("tool_use");
    frames[1]["content_block"] = json!({"type":"tool_use","id":"t","name":"read","input":{"n":1}});
    let (prefix, result) = observe(Anthropic, sse_data(&frames)).await;
    assert_eq!(
        prefix,
        [
            Event::ToolStarted {
                index: 0,
                id: "t".into(),
                name: "read".into()
            },
            Event::ToolFragment {
                index: 0,
                arguments: r#"{"n":1}"#.into()
            },
        ]
    );
    let reply = result.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(reply.calls.len(), 1);
    assert_eq!(reply.calls[0].arguments, json!({"n":1}));
    frames.insert(
        2,
        json!({"type":"content_block_delta","index":0,
        "delta":{"type":"input_json_delta","partial_json":" "}}),
    );
    assert_eq!(
        observe(Anthropic, sse_data(&frames)).await,
        (prefix, Err(Invalid))
    );
}
