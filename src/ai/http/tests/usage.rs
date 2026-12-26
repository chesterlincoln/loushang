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

#[derive(Default)]
struct Recorded(Mutex<Vec<(Usage, Result<Stop, CallError>)>>);
#[async_trait::async_trait]
impl Recorder for Recorded {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.0.lock().unwrap().push((o.usage.clone(), o.result));
    }
}

#[tokio::test]
async fn a_damaged_update_cannot_replace_the_last_valid_counters() {
    let m = model(Chat);
    let wire = [
        json!({"choices":[],"usage":{"prompt_tokens":40,"prompt_cache_hit_tokens":10,"completion_tokens":1}}),
        json!({"choices":[],"usage":{"prompt_tokens":90,"prompt_cache_hit_tokens":20,"completion_tokens":-1}}),
    ].iter().map(|v|format!("data: {v}\n\n")).collect::<String>();
    let (a, peer) = server(&m, "200 OK", wire);
    let recorded = std::sync::Arc::new(Recorded::default());
    let mut options = CallOptions::with_adapter(a);
    options.recorder = Some(recorded.clone());
    let mut r = stream(&m, Context::user("test"), options).await.unwrap();
    let m = r.monitor();
    let known = Usage {
        input: Some(30),
        cache_read: Some(10),
        cache_write: Some(0),
        output: Some(1),
        ..Default::default()
    };
    assert_eq!(r.next().await, Some(Event::Usage(known.clone())));
    assert_eq!(r.next().await, None);
    assert_eq!(r.finish().await, Err(CallError::Protocol));
    assert_eq!(m.snapshot().usage, known);
    assert_eq!(
        *recorded.0.lock().unwrap(),
        vec![(known, Err(CallError::Protocol))]
    );
    peer.join().unwrap();
}
