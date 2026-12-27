//! A metadata frame must never turn misplaced output into a successful tool reply.
use super::*;

async fn before_tool(
    api: Protocol,
    first: Option<&Value>,
) -> (Vec<Event>, Result<Reply, CallError>) {
    let prefix = first.map(|v| format!("data: {v}\n\n")).unwrap_or_default();
    let data = prefix + &tool_result(api, true);
    observe(api, data).await
}

async fn metadata_only(api: Protocol, base: Value, layer: &str, misplaced: &[(&str, Value)]) {
    let expected = before_tool(api, None).await;
    let observed = before_tool(api, Some(&base)).await;
    assert_eq!(observed, expected, "{base}");
    let (published, result) = observed;
    assert!(!published.is_empty());
    let reply = result.unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(reply.calls[0].arguments, json!({"path":"说明.txt"}));
    for (key, payload) in misplaced {
        let mut bad = base.clone();
        bad.pointer_mut(layer).unwrap()[*key] = payload.clone();
        assert_eq!(
            before_tool(api, Some(&bad)).await,
            (vec![], Err(Invalid)),
            "{bad}"
        );
    }
}

#[tokio::test]
async fn messages_metadata_cannot_hide_a_response() {
    metadata_only(
        Anthropic,
        json!({"type":"ping","metadata":{"output":[1]}}),
        "",
        &[
            ("output", json!([{"type":"text","text":"unverified"}])),
            ("response_id", json!("r")),
            ("custom_extension", json!(0)),
            ("item", json!({"type":"function_call"})),
            ("response", json!({"status":"completed"})),
            ("delta", json!("hidden")),
            ("text", json!("hidden")),
        ],
    )
    .await;
}

fn misplaced_output() -> Vec<(&'static str, Value)> {
    vec![
        ("delta", json!("hidden")),
        ("text", json!("hidden")),
        ("output_text", json!("hidden")),
        ("reasoning_text", json!("hidden")),
        ("summary_text", json!("hidden")),
        ("call_id", json!("hidden")),
        ("reasoning", json!("hidden")),
        ("stop_reason", json!("end_turn")),
        ("tool_calls", json!([{}])),
        ("partial_json", json!("{}")),
        ("message", json!({"content":"hidden"})),
    ]
}

#[tokio::test]
async fn responses_metadata_cannot_hide_a_delta() {
    for event in [
        json!({"type":"ping","metadata":{"delta":"opaque"}}),
        json!({"type":"response.queued","response":{"id":"r","status":"queued","output":[]}}),
        json!({"type":"response.in_progress","response":{"status":"in_progress"}}),
        json!({"type":"response.created","response":{"id":"r"}}),
    ] {
        let mut frame = event;
        frame["sequence_number"] = json!(2);
        frame["response_id"] = json!("r");
        let mut bad = misplaced_output();
        bad.push(("custom_extension", json!(42)));
        frame["custom_extension"] = Value::Null;
        metadata_only(Responses, frame, "", &bad).await;
    }
}

#[tokio::test]
async fn response_metadata_distinguishes_text_configuration_from_output() {
    let progress = json!({"type":"response.created","response":{
        "id":"r","model":"m","object":"response","output":[],"metadata":{"arguments":"opaque"},
        "tools":[],"reasoning":{"effort":"low"},"usage":null,"text":{"format":{"type":"text"}}
    }});
    let mut bad = misplaced_output();
    bad.push(("output", json!([{"type":"message","content":[]}])));
    metadata_only(Responses, progress, "/response", &bad).await;
}

#[tokio::test]
async fn progress_status_and_common_errors_stop_before_any_preview() {
    for status in [Value::Null, json!("queued"), json!("in_progress")] {
        let frame = json!({"type":"response.in_progress","response":{"status":status}});
        assert_eq!(
            before_tool(Responses, Some(&frame)).await.1.unwrap().stop,
            Stop::ToolUse
        );
    }
    for status in [json!("completed"), json!(7), json!({})] {
        let frame = json!({"type":"response.in_progress","response":{"status":status}});
        assert_eq!(
            before_tool(Responses, Some(&frame)).await,
            (vec![], Err(Invalid))
        );
    }
    for key in ["error", "refusal"] {
        let mut first = json!({"choices":[{"delta":{"content":"unexpected"}}]});
        first[key] = json!("blocked");
        assert_eq!(
            before_tool(Chat, Some(&first)).await,
            (vec![], Err(Invalid))
        );
    }
}
