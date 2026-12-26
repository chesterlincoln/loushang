use super::*;

async fn collect(api: Protocol, wire: String) -> Result<Reply, CallError> {
    let m = model(api);
    let (a, peer) = server(&m, "200 OK", wire);
    let mut ctx = Context::user("inspect");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object"}),
    });
    let mut opts = CallOptions::with_adapter(a);
    opts.max_attempts = 3;
    let pending = stream(&m, ctx, opts).await.unwrap();
    let view = pending.monitor();
    let result = pending.finish().await;
    peer.join().unwrap();
    assert_eq!(view.snapshot().attempt, 1);
    result
}

#[tokio::test]
async fn event_error_cannot_be_replaced_by_success() {
    for api in [Chat, Responses, Anthropic] {
        for e in [
            "event: error\n\n",
            "event: error\n",
            "event: error\ndata:\n\n",
        ] {
            assert_eq!(
                collect(api, format!("{e}{}", tool_result(api, true))).await,
                Err(Invalid)
            );
        }
    }
}

#[tokio::test]
async fn bom_cannot_hide_a_protocol_error() {
    let wire = format!(
        "\u{feff}data: {{\"error\":\"refused\"}}\n\n{}",
        tool_result(Chat, true)
    );
    assert_eq!(collect(Chat, wire).await, Err(Invalid));
}

#[tokio::test]
async fn frame_limit_includes_comments() {
    let comment = "x".repeat(524288);
    let stream = format!(":{comment}\n:{comment}\n\n{}", tool_result(Chat, true));
    assert_eq!(collect(Chat, stream).await, Err(CallError::Limit));
}

#[tokio::test]
async fn labeled_events_match_the_payload_type() {
    for api in [Anthropic, Responses] {
        let mut wire = String::from("\u{feff}: keepalive\r\n\r\n");
        for line in tool_result(api, true)
            .lines()
            .filter_map(|l| l.strip_prefix("data: "))
        {
            let v: Value = serde_json::from_str(line).unwrap();
            wire.push_str(&format!(
                "event: {}\ndata: {line}\n\n",
                v["type"].as_str().unwrap()
            ));
        }
        assert_eq!(collect(api, wire.clone()).await.unwrap().calls.len(), 1);
        let opt = if api == Anthropic {
            "message_stop"
        } else {
            "response.completed"
        };
        for bad in [
            wire.replacen("event: ", "event: wrong.", 1),
            wire.replacen("event: ", "event: message\nevent: ", 1),
            wire.replacen("event: ", "\u{feff}event: ", 1),
            wire.replacen(
                &format!("event: {opt}"),
                if api == Anthropic {
                    "event: message_start"
                } else {
                    "event: response.created"
                },
                1,
            ),
        ] {
            assert_eq!(collect(api, bad).await, Err(Invalid));
        }
    }
    let source = tool_result(Chat, true);
    for bad in [
        "event: message\nevent: message\n",
        "event: delta\n",
        "event: refused\n\n",
        "\n\u{feff}event: error\n",
    ] {
        assert_eq!(collect(Chat, format!("{bad}{source}")).await, Err(Invalid));
    }
    assert_eq!(
        collect(Chat, format!("\u{feff}event: message\n{source}"))
            .await
            .unwrap()
            .calls
            .len(),
        1
    );
}

#[tokio::test]
async fn conflicting_sequence_and_final_usage_identity_fail_closed() {
    let msg = [
        json!({"type":"message_start","message":{}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"ok"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}}),
        json!({"type":"message_stop"}),
    ];
    let mut bad = msg.clone();
    bad[3]["delta"]["stop_sequence"] = json!("bad");
    assert_eq!(
        read_wire(Anthropic, msg.to_vec(), false)
            .await
            .unwrap()
            .text,
        "ok"
    );
    assert_eq!(
        read_wire(Anthropic, bad.to_vec(), false).await,
        Err(Invalid)
    );
    let wire = tool_result(Chat, true)
        .replacen(
            "data: {",
            "data: {\"id\":\"r\",\"usage\":{\"prompt_tokens\":11},",
            1,
        )
        .replace("\"choices\":[]", "\"id\":\"other\",\"choices\":[]");
    let success = collect(Chat, wire.replace("other", "r")).await.unwrap();
    assert_eq!(success.calls.len(), 1);
    assert_eq!(success.usage.input, Some(11));
    assert_eq!(success.usage.output, Some(7));
    let m = model(Chat);
    let (a, peer) = server(&m, "200 OK", wire);
    let mut ctx = Context::user("read");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object"}),
    });
    let pending = stream(&m, ctx, CallOptions::with_adapter(a)).await.unwrap();
    let view = pending.monitor();
    assert_eq!(pending.finish().await, Err(Invalid));
    peer.join().unwrap();
    assert_eq!(view.snapshot().usage.input, Some(11));
    assert_eq!(view.snapshot().usage.output, None);
}

struct Chunks {
    wire: String,
    split: usize,
}
#[async_trait::async_trait]
impl Adapter for Chunks {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        let mut decoder = decode::Decoder::new(Chat, out);
        let mut frames = sse::Frames::default();
        let (left, right) = self.wire.as_bytes().split_at(self.split);
        for chunk in [left, right] {
            if frames.receive(chunk, &mut decoder).await? {
                return Ok(());
            }
        }
        Err(Invalid)
    }
}

async fn at_budget(tail: &str, extra: usize, split: usize) -> (Result<Reply, CallError>, Usage) {
    let mut wire = String::new();
    let pad = RESPONSE_LIMIT + extra - tail.len();
    for _ in 0..8 {
        wire.push(':');
        wire.push_str(&"x".repeat(1_000_000));
        wire.push_str("\n\n");
    }
    wire.push(':');
    wire.push_str(&"x".repeat(pad - wire.len() - 2));
    wire.push_str("\n\n");
    wire.push_str(tail);
    assert_eq!(wire.len(), RESPONSE_LIMIT + extra);
    wire.push('\n');
    let m = model(Chat);
    let mut ctx = Context::user("inspect");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object"}),
    });
    let pending = stream(&m, ctx, CallOptions::with_adapter(Chunks { wire, split }))
        .await
        .unwrap();
    let view = pending.monitor();
    let r = pending.finish().await;
    (r, view.snapshot().usage)
}

#[tokio::test]
async fn response_limit_is_independent_of_last_chunk() {
    let source = tool_result(Chat, true).replace("\r\n", "\n");
    let (left, u) = at_budget(&source, 0, RESPONSE_LIMIT).await;
    let (right, v) = at_budget(&source, 0, 0).await;
    assert_eq!(left.as_ref().unwrap().calls.len(), 1);
    assert_eq!(u.output, Some(7));
    assert_eq!(left, right);
    assert_eq!(u, v);
    for split in [0, RESPONSE_LIMIT] {
        let (r, u) = at_budget(&source, 1, split).await;
        assert_eq!(r, Err(CallError::Limit));
        assert_eq!(u.output, Some(7));
        let broken = source.replace("data: [DONE]", "event: error");
        let (r, u) = at_budget(&broken, 0, split).await;
        assert_eq!(r, Err(Invalid));
        assert_eq!(u.output, Some(7));
    }
}

#[tokio::test]
async fn explicit_splits_inside_bom_and_crlf_preserve_delivery() {
    let m = model(Chat);
    let wire = format!("\u{feff}{}", tool_result(Chat, true));
    let mut ctx = Context::user("inspect");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "inspect".into(),
        parameters: json!({"type":"object"}),
    });
    let expected = collect(Chat, wire.clone()).await.unwrap();
    for split in [1, 2]
        .into_iter()
        .chain(wire.match_indices("\r\n").map(|(i, _)| i + 1))
    {
        let opts = CallOptions::with_adapter(Chunks {
            wire: wire.clone(),
            split,
        });
        let actual = stream(&m, ctx.clone(), opts)
            .await
            .unwrap()
            .finish()
            .await
            .unwrap();
        assert_eq!(actual, expected);
    }
}
