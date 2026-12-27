use super::*;
async fn chat(updates: Vec<Value>) -> Result<Reply, CallError> {
    let mut frames = vec![json!({"choices":[{"delta":{"content":"x"},"finish_reason":"stop"}]})];
    frames.extend(updates.into_iter().map(|u| json!({"choices":[],"usage":u})));
    read_wire(Chat, frames, true).await
}
#[tokio::test]
async fn partial_cache_data_is_not_charged_twice() {
    let inputs = json!({"prompt_tokens":100,"completion_tokens":15});
    let hit = json!({"prompt_tokens_details":{"cached_tokens":40}});
    let mut actual = vec![];
    for updates in [vec![inputs.clone(), hit.clone()], vec![hit, inputs]] {
        let r = chat(updates).await.unwrap();
        actual.push((r.usage.input, r.usage.cache_read));
    }
    assert_eq!(actual, vec![(Some(60), Some(40)); 2]);
}
#[tokio::test]
async fn empty_usage_does_not_invent_a_zero() {
    let r = chat(vec![json!({})]).await.unwrap();
    assert_eq!(r.usage, Usage::default());
}
#[tokio::test]
async fn cache_cannot_exceed_the_received_input() {
    let r = chat(vec![
        json!({"prompt_tokens":100,"prompt_cache_hit_tokens":30,"completion_tokens":1}),
        json!({"prompt_cache_hit_tokens":140}),
    ])
    .await;
    assert_eq!(r, Err(CallError::Protocol));
}

#[tokio::test]
async fn updates_replace_prior_values_even_at_zero() {
    let r=chat(vec![
        json!({"prompt_tokens":120,"prompt_cache_hit_tokens":30}),
        json!({"prompt_tokens":100}),
        json!({"prompt_tokens_details":{"cached_tokens":0}}),
        json!({"completion_tokens":10,"total_tokens":110,"completion_tokens_details":{"reasoning_tokens":2}}),
    ]).await.unwrap();
    assert_eq!(
        r.usage,
        Usage {
            input: Some(100),
            output: Some(10),
            cache_read: Some(0),
            cache_write: Some(0),
            reasoning: Some(2),
            total: Some(110)
        }
    );
    let cost = r.cost.unwrap();
    assert!((cost.total - (100. * 0.435 + 10. * 0.87) / 1e6).abs() < 1e-14);
}
#[tokio::test]
async fn reject_wrong_types_and_conflicting_cache_aliases() {
    for bad in [
        json!({"prompt_tokens_details":[]}),
        json!({"completion_tokens_details":"error"}),
        json!({"prompt_tokens":"100"}),
        json!({"completion_tokens":-2}),
        json!({"total_tokens":1.5}),
        json!({"prompt_tokens_details":{"cached_tokens":2},"prompt_cache_hit_tokens":3}),
    ] {
        assert_eq!(chat(vec![bad]).await, Err(CallError::Protocol));
    }
}
#[tokio::test]
async fn responses_and_messages_use_different_input_semantics() {
    let u = json!({"input_tokens":30,"input_tokens_details":{"cached_tokens":8},"output_tokens":7,"total_tokens":37});
    let payload = json!({"output":[{"type":"message","content":[{"type":"output_text","text":"ok"}]}],"status":"completed","usage":u});
    let (a, peer) = server(&model(Responses), "200 OK", payload.to_string());
    let full = complete(
        &model(Responses),
        Context::user("hi"),
        CallOptions::with_adapter(a),
    )
    .await
    .unwrap();
    peer.join().unwrap();
    let streamed = read_wire(
        Responses,
        vec![
            json!({"type":"response.output_text.delta","delta":"ok"}),
            json!({"type":"response.completed","response":{"status":"completed","usage":u}}),
        ],
        true,
    )
    .await
    .unwrap();
    assert_eq!(full.usage, streamed.usage);
    assert_eq!(full.usage.input, Some(22));
    assert_eq!(full.usage.cache_read, Some(8));
    assert_eq!(full.usage.total, Some(37));
    let messages=read_wire(Anthropic,vec![
        json!({"type":"message_start","message":{"usage":{"input_tokens":30,"cache_read_input_tokens":8,"cache_creation_input_tokens":3}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"ok"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":7}}),
        json!({"type":"message_stop"})
    ],true).await.unwrap();
    assert_eq!(
        messages.usage,
        Usage {
            input: Some(30),
            output: Some(7),
            cache_read: Some(8),
            cache_write: Some(3),
            ..Default::default()
        }
    );
}

#[tokio::test]
async fn a_tail_without_counters_creates_no_usage_event() {
    let m = model(Chat);
    let wire = [
        json!({"choices":[{"delta":{"content":"reply"},"finish_reason":"stop"}]}),
        json!({"choices":[],"usage":{}}),
        json!({"choices":[],"usage":{"prompt_tokens":null,"future":5}}),
    ]
    .iter()
    .map(|v| format!("data: {v}\n\n"))
    .collect::<String>()
        + "data: [DONE]\n\n";
    let (a, peer) = server(&m, "200 OK", wire);
    let mut r = stream(&m, Context::user("hi"), CallOptions::with_adapter(a))
        .await
        .unwrap();
    assert_eq!(r.next().await, Some(Event::Text("reply".into())));
    assert_eq!(r.next().await, None);
    assert_eq!(r.finish().await.unwrap().usage, Usage::default());
    peer.join().unwrap();
}

type Completion = (u16, Usage, Result<Stop, CallError>);

#[derive(Default)]
struct Recorded(Mutex<Vec<Completion>>);
#[async_trait::async_trait]
impl Recorder for Recorded {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.0
            .lock()
            .unwrap()
            .push((o.attempts, o.usage.clone(), o.result));
    }
}

impl Recorded {
    fn options(self: &std::sync::Arc<Self>, adapter: HttpAdapter) -> CallOptions {
        let mut options = CallOptions::with_adapter(adapter);
        options.recorder = Some(self.clone());
        options
    }

    fn assert_finished(&self, usage: Usage, result: Result<Stop, CallError>) {
        assert_eq!(*self.0.lock().unwrap(), [(1, usage, result)]);
    }
}

async fn check_text_counters(
    api: Protocol,
    wire: String,
    expected: &[Event],
    usage: Usage,
    expected_text: Result<&str, CallError>,
) {
    let m = model(api);
    let (adapter, peer) = server(&m, "200 OK", wire);
    let recorded = std::sync::Arc::new(Recorded::default());
    let mut stream = stream(&m, Context::user("test"), recorded.options(adapter))
        .await
        .unwrap();
    let monitor = stream.monitor();
    for event in expected {
        assert_eq!(stream.next().await.as_ref(), Some(event));
    }
    assert_eq!(stream.next().await, None);
    let result = stream.finish().await;
    peer.join().unwrap();
    let outcome = expected_text.clone().map(|_| Stop::Complete);
    let snapshot = monitor.snapshot();
    assert_eq!(snapshot.attempt, 1);
    assert_eq!(snapshot.usage, usage);
    assert_eq!(snapshot.stage, Stage::Finished(outcome.clone()));
    let actual = result.map(|reply| {
        assert_eq!(reply.stop, Stop::Complete);
        assert_eq!(reply.usage, usage);
        reply.text
    });
    assert_eq!(actual, expected_text.map(String::from));
    recorded.assert_finished(usage, outcome);
}

fn chat_counters(input: u64, hits: u64) -> Usage {
    Usage {
        input: Some(input),
        cache_read: Some(hits),
        cache_write: Some(0),
        output: Some(1),
        ..Default::default()
    }
}

fn updates(output: i64) -> String {
    sse_data(&[
        json!({"choices":[],"usage":{"prompt_tokens":40,"prompt_cache_hit_tokens":10,"completion_tokens":1}}),
        json!({"choices":[],"usage":{"prompt_tokens":90,"prompt_cache_hit_tokens":20,"completion_tokens":output}}),
    ])
}

#[tokio::test]
async fn a_damaged_update_cannot_replace_the_last_valid_counters() {
    let first = chat_counters(30, 10);
    let last = chat_counters(70, 20);
    let expected = [
        Event::Usage(first.clone()),
        Event::Usage(last.clone()),
        Event::Text("a".into()),
        Event::Text("b".into()),
    ];
    let tail = sse_data(&[
        json!({"choices":[{"delta":{"content":"a"}}]}),
        json!({"choices":[{"delta":{"content":"b"},"finish_reason":"stop"}]}),
    ]) + "data: [DONE]\n\n";
    check_text_counters(Chat, updates(1) + &tail, &expected, last, Ok("ab")).await;
    for wire in [updates(-1) + &tail, updates(-1)] {
        check_text_counters(Chat, wire, &expected[..1], first.clone(), Err(Invalid)).await;
    }
}

#[tokio::test]
async fn messages_validate_each_cache_bucket_without_inferring_writes() {
    for (minutes, hour, outcome) in [
        (2, 3, Ok("中")),
        (-1, 3, Err(Invalid)),
        (2, -1, Err(Invalid)),
    ] {
        let bins = json!({"ephemeral_5m_input_tokens":minutes,"ephemeral_1h_input_tokens":hour});
        let wire = sse_data(&[
            json!({"type":"message_start","message":{"usage":{"cache_creation":bins}}}),
            json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":"中"}}),
            json!({"type":"content_block_stop","index":1}),
            json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}}),
            json!({"type":"message_stop"}),
        ]);
        let text = [Event::Text("中".into())];
        let expected = if outcome.is_ok() { &text[..] } else { &[] };
        check_text_counters(Anthropic, wire, expected, Usage::default(), outcome).await;
    }
}

fn output_only() -> Usage {
    Usage {
        output: Some(7),
        cache_write: Some(0),
        ..Default::default()
    }
}

#[tokio::test]
async fn full_chat_records_valid_usage_even_if_the_stop_is_missing() {
    let body: Value = serde_json::from_str(&tool_result(Chat, false)).unwrap();
    let mut missing_stop = body.clone();
    missing_stop["choices"][0]
        .as_object_mut()
        .unwrap()
        .remove("finish_reason");
    let mut bad_usage = body.clone();
    bad_usage["usage"]["completion_tokens"] = json!(-1);
    let m = model(Chat);
    let mut ctx = Context::user("read");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object"}),
    });
    for (payload, usage, outcome) in [
        (body, output_only(), Ok(Stop::ToolUse)),
        (missing_stop, output_only(), Err(Invalid)),
        (bad_usage, Usage::default(), Err(Invalid)),
    ] {
        let (adapter, peer) = server(&m, "200 OK", payload.to_string());
        let recorded = std::sync::Arc::new(Recorded::default());
        let result = complete(&m, ctx.clone(), recorded.options(adapter)).await;
        peer.join().unwrap();
        assert_eq!(result.map(|r| r.stop), outcome);
        recorded.assert_finished(usage, outcome);
    }
}

#[tokio::test]
async fn chat_rejects_repeated_identity_before_the_next_fragment_or_usage() {
    let expected = [
        Event::ToolStarted {
            index: 0,
            id: "t".into(),
            name: "read".into(),
        },
        Event::ToolFragment {
            index: 0,
            arguments: "{".into(),
        },
        Event::ToolFragment {
            index: 0,
            arguments: "\"n\":1}".into(),
        },
        Event::Usage(output_only()),
    ];
    let rest = json!({"index":0,"function":{"arguments":"\"n\":1}"}});
    let mut null_id = rest.clone();
    null_id["id"] = Value::Null;
    let mut null_name = rest.clone();
    null_name["function"]["name"] = Value::Null;
    let mut repeated_id = rest.clone();
    repeated_id["id"] = json!("t");
    let mut repeated_name = rest.clone();
    repeated_name["function"]["name"] = json!("read");
    for second in [rest, null_id, null_name] {
        let (events, result) = observe(Chat, tool_continuation(second)).await;
        assert_eq!(events, expected);
        let reply = result.unwrap();
        assert_eq!(reply.stop, Stop::ToolUse);
        assert_eq!(reply.usage, output_only());
        assert_eq!(
            reply.calls,
            [ToolCall {
                id: "t".into(),
                name: "read".into(),
                arguments: json!({"n":1}),
            }]
        );
    }
    for second in [repeated_id, repeated_name] {
        let (events, result) = observe(Chat, tool_continuation(second)).await;
        assert_eq!(events, expected[..2]);
        assert_eq!(result, Err(Invalid));
    }
}

fn tool_continuation(second: Value) -> String {
    let first = json!({"index":0,"id":"t","function":{"name":"read","arguments":"{"}});
    sse_data(&[
        json!({"choices":[{"delta":{"tool_calls":[first]}}]}),
        json!({"choices":[{"delta":{"tool_calls":[second]},"finish_reason":"tool_calls"}]}),
        json!({"choices":[],"usage":{"completion_tokens":7}}),
    ]) + "data: [DONE]\n\n"
}

#[tokio::test]
async fn responses_progress_cannot_supply_missing_final_usage() {
    let progress = json!({"type":"response.in_progress","response":{
        "status":"in_progress","usage":{"input_tokens":30}
    }});
    let text = json!({"type":"response.output_text.delta","delta":"ok"});
    let end = json!({"type":"response.completed","response":{
        "status":"completed","usage":{
            "input_tokens_details":{"cached_tokens":8},"output_tokens":7,"total_tokens":37
        }
    }});
    let (events, result) = observe(Responses, sse_data(&[progress, text, end])).await;
    let usage = Usage {
        cache_read: Some(8),
        cache_write: Some(0),
        output: Some(7),
        total: Some(37),
        ..Usage::default()
    };
    assert_eq!(
        events,
        [Event::Text("ok".into()), Event::Usage(usage.clone())]
    );
    let reply = result.unwrap();
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(reply.usage, usage);
}
