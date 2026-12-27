//! Observe every preview and independently check the batch that finish confirms.
use super::*;

fn start(index: u32, id: &str) -> Event {
    Event::ToolStarted {
        index,
        id: id.into(),
        name: "read".into(),
    }
}

fn fragment(index: u32, text: &str) -> Event {
    Event::ToolFragment {
        index,
        arguments: text.into(),
    }
}

fn proposal(id: &str, path: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "read".into(),
        arguments: json!({"file":path}),
    }
}

fn messages() -> Vec<Value> {
    vec![
        json!({"type":"message_start","message":{"usage":{"input_tokens":8}}}),
        json!({"type":"content_block_start","index":3,"content_block":{"type":"text","text":"借"}}),
        json!({"type":"content_block_start","index":6,"content_block":{"type":"thinking","thinking":"甲"}}),
        json!({"type":"content_block_start","index":8,"content_block":{"type":"tool_use","id":"a","name":"read","input":{}}}),
        json!({"type":"content_block_delta","index":8,"delta":{"type":"input_json_delta","partial_json":r#"{"file":"#}}),
        json!({"type":"content_block_delta","index":6,"delta":{"type":"thinking_delta","thinking":"乙"}}),
        json!({"type":"content_block_delta","index":3,"delta":{"type":"text_delta","text":"阅"}}),
        json!({"type":"content_block_delta","index":6,"delta":{"type":"signature_delta","signature":"opaque"}}),
        json!({"type":"content_block_stop","index":6}),
        json!({"type":"content_block_delta","index":8,"delta":{"type":"input_json_delta","partial_json":r#""表.md"}"#}}),
        json!({"type":"content_block_stop","index":3}),
        json!({"type":"content_block_stop","index":8}),
        json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":4}}),
        json!({"type":"message_stop"}),
    ]
}

#[tokio::test]
async fn messages_publish_in_arrival_order_but_confirm_only_after_stop() {
    let input = Usage {
        input: Some(8),
        ..Usage::default()
    };
    let total = Usage {
        output: Some(4),
        ..input
    };
    let expected = vec![
        Event::Usage(input),
        Event::Text("借".into()),
        Event::Reasoning("甲".into()),
        start(8, "a"),
        fragment(8, r#"{"file":"#),
        Event::Reasoning("乙".into()),
        Event::Text("阅".into()),
        fragment(8, r#""表.md"}"#),
        Event::Usage(total.clone()),
    ];
    for (reason, stop, calls) in [
        ("tool_use", Stop::ToolUse, vec![proposal("a", "表.md")]),
        ("max_tokens", Stop::Length, vec![]),
    ] {
        let mut frames = messages();
        frames[12]["delta"]["stop_reason"] = json!(reason);
        let (events, result) = observe(Anthropic, sse_data(&frames)).await;
        assert_eq!(events, expected);
        let reply = result.unwrap();
        assert_eq!((reply.stop, reply.calls), (stop, calls));
        assert_eq!(
            (reply.text.as_str(), reply.reasoning.as_str()),
            ("借阅", "甲乙")
        );
        assert_eq!(reply.usage, total);
    }
    let mut missing = messages();
    missing.pop();
    assert_eq!(
        observe(Anthropic, sse_data(&missing)).await,
        (expected, Err(Invalid))
    );
}

fn responses() -> Vec<Value> {
    let items = [
        json!({"type":"function_call","id":"right","call_id":"z","name":"read"}),
        json!({"type":"function_call","id":"left","call_id":"a","name":"read"}),
    ];
    let mut frames = Vec::new();
    for i in [1, 0] {
        frames.push(json!({"type":"response.output_item.added","output_index":i,"item":items[i]}));
    }
    for (i, value) in [
        (1, r#"{"fil"#),
        (0, r#"{"file":"甲"#),
        (1, r#"e":"乙.md"}"#),
        (0, r#".md"}"#),
    ] {
        frames.push(
            json!({"type":"response.function_call_arguments.delta","output_index":i,
            "item_id":items[i]["id"],"delta":value}),
        );
    }
    let mut output = items;
    for (i, args) in [r#"{"file":"甲.md"}"#, r#"{"file":"乙.md"}"#]
        .into_iter()
        .enumerate()
    {
        output[i]["arguments"] = json!(args);
        frames.push(
            json!({"type":"response.function_call_arguments.done","output_index":i,
            "item_id":output[i]["id"],"arguments":args}),
        );
        frames.push(json!({"type":"response.output_item.done","output_index":i,"item":output[i]}));
    }
    frames.push(
        json!({"type":"response.completed","response":{"status":"completed","output":output}}),
    );
    frames
}

#[tokio::test]
async fn responses_confirm_interleaved_arguments_in_index_order_or_reject_both() {
    let expected = vec![
        start(1, "a"),
        start(0, "z"),
        fragment(1, r#"{"fil"#),
        fragment(0, r#"{"file":"甲"#),
        fragment(1, r#"e":"乙.md"}"#),
        fragment(0, r#".md"}"#),
    ];
    let frames = responses();
    let (events, result) = observe(Responses, sse_data(&frames)).await;
    assert_eq!(events, expected);
    let reply = result.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(
        reply.calls,
        [proposal("z", "甲.md"), proposal("a", "乙.md")]
    );
    let mut space = frames.clone();
    space[8]["arguments"] = json!(r#"{"file":"乙.md"} "#);
    let mut changed = frames;
    changed[10]["response"]["output"][1]["arguments"] = json!(r#"{"file":"甲.md"}"#);
    for bad in [space, changed] {
        let (events, result) = observe(Responses, sse_data(&bad)).await;
        assert_eq!(events, expected);
        assert_eq!(result, Err(Invalid));
    }
}

#[tokio::test]
async fn cancellation_after_the_last_preview_vetoes_confirmation() {
    for (api, frames, last) in [
        (
            Anthropic,
            messages(),
            Event::Usage(Usage {
                input: Some(8),
                output: Some(4),
                ..Usage::default()
            }),
        ),
        (Responses, responses(), fragment(0, r#".md"}"#)),
    ] {
        let (events, stream, cancel) = previews(api, sse_data(&frames)).await;
        assert_eq!(events.last(), Some(&last));
        cancel.cancel();
        assert_eq!(stream.finish().await, Err(CallError::Cancelled));
    }
}
