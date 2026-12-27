use super::*;
#[test]
fn bound_credential_is_private() {
    let c = Catalog::builtin().unwrap();
    let m = c.resolve("deepseek:deepseek-v4-pro").unwrap();
    let a = HttpAdapter::api_key(m, "fictional").unwrap();
    assert!(a.auth.1 == "Bearer fictional" && a.auth.1.is_sensitive());
    assert_eq!(a.model.id(), m.id());
}

use Protocol::{
    AnthropicMessages as Anthropic, OpenAiCompletions as Chat, OpenAiResponses as Responses,
};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::Mutex,
    thread,
    time::Duration,
};

fn model(api: Protocol) -> Model {
    Catalog::builtin()
        .unwrap()
        .resolve(match api {
            Chat => "deepseek:deepseek-v4-pro",
            Responses => "dashscope:qwen4-max",
            Anthropic => "minimax:MiniMax-M3",
        })
        .unwrap()
        .clone()
}

#[derive(Default)]
struct Captured(Mutex<Option<Value>>);
#[async_trait::async_trait]
impl Recorder for Captured {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        *self.0.lock().unwrap() = Some(p.body.clone());
        Ok(())
    }
}

fn header_values<'a>(received: &'a str, key: &str) -> Vec<&'a str> {
    received
        .lines()
        .filter_map(|line| line.split_once(": "))
        .filter_map(|(k, v)| (k == key).then_some(v))
        .collect()
}

fn server(
    model: &Model,
    status: &str,
    data: String,
) -> (HttpAdapter, thread::JoinHandle<(String, Vec<u8>)>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut a = match model.authentication() {
        Authentication::OAuthBearer => HttpAdapter::bearer(model, "fAkE-TokEN"),
        _ => HttpAdapter::api_key(model, "fAkE-TokEN"),
    }
    .unwrap();
    // Rebuild from the listener, never fall back to the remote URL.
    let suffix = a
        .endpoint
        .strip_prefix(model.base_url().trim_end_matches('/'))
        .unwrap();
    assert!(matches!(
        suffix,
        "/v1/messages" | "/chat/completions" | "/responses"
    ));
    let path = url::Url::parse(&a.endpoint).unwrap();
    a.endpoint = format!("http://{}{}", listener.local_addr().unwrap(), path.path());
    let status = status.to_string();
    let handle = thread::spawn(move || serve_once(&listener, &status, &data));
    (a, handle)
}

fn serve_once(listener: &TcpListener, status: &str, data: &str) -> (String, Vec<u8>) {
    let (conn, _) = listener.accept().unwrap();
    serve_connection(conn, status, data)
}

fn serve_connection(mut conn: std::net::TcpStream, status: &str, data: &str) -> (String, Vec<u8>) {
    conn.set_write_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let mut request = Vec::new();
    let mut ch = [0u8; 1];
    while !request.ends_with(b"\r\n\r\n") {
        conn.read_exact(&mut ch).unwrap();
        request.push(ch[0]);
        assert!(request.len() < 32768);
    }
    let raw = String::from_utf8(request).unwrap();
    let headers = raw
        .lines()
        .map(|line| match line.split_once(": ") {
            Some((key, value)) => format!("{}: {value}", key.to_ascii_lowercase()),
            None => line.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let n: usize = headers
        .lines()
        .find_map(|s| s.strip_prefix("content-length: "))
        .unwrap()
        .parse()
        .unwrap();
    // The test peer accepts only the same maximum body as the HTTP adapter.
    assert!(n <= 16 * 1024 * 1024, "request exceeds the transport limit");
    let mut body = vec![0; n];
    conn.read_exact(&mut body).unwrap();
    let head = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        data.len()
    );
    conn.write_all(head.as_bytes()).unwrap();
    for chunk in data
        .as_bytes()
        .chunks(if data.len() > 65536 { 65536 } else { 7 })
    {
        if conn.write_all(chunk).is_err() {
            break;
        }
    }
    (headers, body)
}

fn tool_result(api: Protocol, stream: bool) -> String {
    let args = json!({"path":"说明.txt"});
    if !stream {
        return match api{
            Chat=>json!({"choices":[{"message":{"tool_calls":[{"id":"t","function":{"name":"read","arguments":args.to_string()}}]},"finish_reason":"tool_calls"}],"usage":{"completion_tokens":7}}),
            Responses=>json!({"output":[{"type":"function_call","call_id":"t","name":"read","arguments":args.to_string()}],"status":"completed","usage":{"output_tokens":7}}),
            Anthropic=>json!({"content":[{"type":"tool_use","id":"t","name":"read","input":args}],"usage":{"output_tokens":7},"stop_reason":"tool_use"}),
        }.to_string();
    }
    let mut blocks = match api {
        Chat => vec![
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"t","function":{"name":"read","arguments":"{"}}]}}]}),
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"path\":\"说明.txt\"}"}}]},"finish_reason":"tool_calls"}]}),
            json!({"choices":[],"usage":{"completion_tokens":7}}),
        ],
        Responses => vec![
            json!({"type":"response.output_item.added","output_index":3,"item":{"type":"function_call","id":"item","call_id":"t","name":"read"}}),
            json!({"type":"response.function_call_arguments.delta","output_index":3,"delta":args.to_string()}),
            json!({"type":"response.function_call_arguments.done","output_index":3,"arguments":args.to_string()}),
            json!({"type":"response.completed","response":{"status":"completed","usage":{"output_tokens":7}}}),
        ],
        Anthropic => vec![
            json!({"type":"message_start","message":{"usage":{"input_tokens":11}}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t","name":"read","input":{}}}),
            json!({"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":args.to_string()}}),
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":7}}),
            json!({"type":"message_stop"}),
        ],
    };
    let mut result: String = blocks
        .drain(..)
        .map(|block| format!("data: {block}\r\n\r\n"))
        .collect();
    if api == Chat {
        result.push_str("data: [DONE]\r\n\r\n");
    }
    result
}

#[tokio::test]
async fn three_protocols_send_frozen_bytes_and_pair_tool_results() {
    for api in [Chat, Responses, Anthropic] {
        let m = model(api);
        for streaming in [false, true] {
            let mut ctx = Context::user("read");
            ctx.tools.push(Tool {
                name: "read".into(),
                description: "view".into(),
                parameters: json!({"type":"object","required":["path"]}),
            });
            let (a, handle) = server(&m, "200 OK", tool_result(api, streaming));
            let preview = a
                .prepare(Request {
                    model: &m,
                    context: &ctx,
                    generation: &Generation::default(),
                    streaming,
                    schema: None,
                })
                .unwrap();
            let audit = std::sync::Arc::new(Captured::default());
            let mut opts = CallOptions::with_adapter(a);
            opts.recorder = Some(audit.clone());
            let reply = if streaming {
                stream(&m, ctx.clone(), opts)
                    .await
                    .unwrap()
                    .finish()
                    .await
                    .unwrap()
            } else {
                complete(&m, ctx.clone(), opts).await.unwrap()
            };
            let (headers, body) = handle.join().unwrap();
            let recorded = audit.0.lock().unwrap().take().unwrap();
            assert_eq!(preview, recorded);
            assert_eq!(body, serde_json::to_vec(&recorded["body"]).unwrap());
            assert!(!recorded.to_string().contains("fAkE-TokEN"));
            let (path, auth) = match api {
                Chat => ("/chat/completions", "authorization: Bearer fAkE-TokEN"),
                Responses => ("/responses", "authorization: Bearer fAkE-TokEN"),
                Anthropic => ("/v1/messages", "x-api-key: fAkE-TokEN"),
            };
            let base = url::Url::parse(m.base_url()).unwrap();
            let prefix = base.path().trim_end_matches('/');
            assert!(headers.starts_with(&format!("POST {prefix}{path} ")));
            assert!(headers.contains(auth));
            assert_eq!(reply.stop, Stop::ToolUse);
            assert_eq!(reply.calls[0].arguments["path"], "说明.txt");
            assert_eq!(reply.usage.output, Some(7));
            ctx.messages.push(reply.into());
            ctx.messages.push(Message::Tool {
                id: "t".into(),
                content: "ok".into(),
                failed: false,
            });
            let a = HttpAdapter::api_key(&m, "fake").unwrap();
            let p = a
                .prepare(Request {
                    model: &m,
                    context: &ctx,
                    streaming,
                    generation: &Generation::default(),
                    schema: None,
                })
                .unwrap();
            let b = &p["body"];
            match api {
                Chat => assert_eq!(b["messages"][2]["tool_call_id"], "t"),
                Responses => assert_eq!(b["input"][2]["call_id"], "t"),
                Anthropic => assert_eq!(b["messages"][2]["content"][0]["tool_use_id"], "t"),
            }
        }
    }
}

#[tokio::test]
async fn interrupted_responses_http_errors_and_redirects_cannot_succeed() {
    for api in [Chat, Responses, Anthropic] {
        let m = model(api);
        for (status, data, expected) in [
            ("200 OK", ": ping\n\n", Invalid),
            ("200 OK", "data: {\n\n", Invalid),
            ("403 Forbidden", "confidential", Auth),
            ("429 Too Many Requests", "private", CallError::Unavailable),
            (
                "302 Found\r\nLocation: http://127.0.0.1:1/leak",
                "",
                Invalid,
            ),
        ] {
            let (a, handle) = server(&m, status, data.into());
            let events = stream(&m, Context::user("hi"), CallOptions::with_adapter(a))
                .await
                .unwrap();
            assert_eq!(events.finish().await, Err(expected));
            handle.join().unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cancelling_live_response_releases_socket() {
    for api in [Chat, Responses, Anthropic] {
        let m = model(api);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut a = HttpAdapter::api_key(&m, "dummy").unwrap();
        a.endpoint = format!("http://{}/", listener.local_addr().unwrap());
        let peer = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            let mut buffer = [0; 8192];
            assert!(conn.read(&mut buffer).unwrap() > 0);
            let start = match api {
                Chat => json!({"choices":[{"delta":{"content":"a"}}]}),
                Responses => json!({"type":"response.output_text.delta","delta":"a"}),
                Anthropic => {
                    json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"a"}})
                }
            };
            let mut wire =
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
                    .to_owned();
            if api == Anthropic {
                wire.push_str("data: {\"type\":\"message_start\",\"message\":{}}\n\n");
            }
            conn.write_all(format!("{wire}data: {start}\n\n").as_bytes())
                .unwrap();
            loop {
                match conn.read(&mut buffer) {
                    Ok(0) => return,
                    Ok(_) => continue,
                    Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => return,
                    Err(e) => panic!("connection still open: {e}"),
                }
            }
        });
        let options = CallOptions::with_adapter(a);
        let token = options.cancellation.clone();
        let mut events = stream(&m, Context::user("test"), options).await.unwrap();
        assert_eq!(events.next().await, Some(Event::Text("a".into())));
        token.cancel();
        assert_eq!(events.finish().await, Err(CallError::Cancelled));
        tokio::task::spawn_blocking(move || peer.join().unwrap())
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn textual_full_responses_and_sse_must_agree() {
    for api in [Chat, Responses, Anthropic] {
        let m = model(api);
        let (full, parts) = match api {
            Chat => (
                json!({"choices":[{"message":{"content":"好"},"finish_reason":"stop"}]}),
                vec![json!({"choices":[{"delta":{"content":"好"},"finish_reason":"stop"}]})],
            ),
            Responses => (
                json!({"status":"completed","output":[{"type":"message","content":[{"type":"output_text","text":"好"}]}]}),
                vec![
                    json!({"type":"response.output_text.delta","delta":"好"}),
                    json!({"type":"response.completed","response":{"status":"completed"}}),
                ],
            ),
            Anthropic => (
                json!({"content":[{"type":"text","text":"好"}],"stop_reason":"end_turn"}),
                vec![
                    json!({"type":"message_start","message":{}}),
                    json!({"type":"content_block_start","content_block":{"type":"text","text":""},"index":0}),
                    json!({"type":"content_block_delta","delta":{"type":"text_delta","text":"好"},"index":0}),
                    json!({"type":"content_block_stop","index":0}),
                    json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}}),
                    json!({"type":"message_stop"}),
                ],
            ),
        };
        let mut wire: String = parts.iter().map(|p| format!("data: {p}\n\n")).collect();
        if api == Chat {
            wire.push_str("data: [DONE]\n\n");
        }
        let (a, peer) = server(&m, "200 OK", full.to_string());
        let r = complete(&m, Context::user("hi"), CallOptions::with_adapter(a))
            .await
            .unwrap();
        peer.join().unwrap();
        assert_eq!(r.text, "好");
        let (a, peer) = server(&m, "200 OK", wire);
        let mut events = stream(&m, Context::user("hi"), CallOptions::with_adapter(a))
            .await
            .unwrap();
        assert_eq!(events.next().await, Some(Event::Text("好".into())));
        assert_eq!(events.finish().await.unwrap(), r);
        peer.join().unwrap();
    }
}

struct Tamper(HttpAdapter);
#[async_trait::async_trait]
impl Adapter for Tamper {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.0.prepare(r)
    }
    async fn send(&self, p: &Value, out: &Output) -> Result<(), CallError> {
        let mut altered = p.clone();
        altered["body"]["messages"][0]["content"] = json!("replaced");
        self.0.send(&altered, out).await
    }
}
#[tokio::test]
async fn replacement_after_record_cannot_use_credentials() {
    let m = model(Chat);
    let mut a = HttpAdapter::api_key(&m, "test-only").unwrap();
    a.endpoint = "http://127.0.0.1:0/".into();
    let opts = CallOptions::with_adapter(Tamper(a));
    assert_eq!(
        complete(&m, Context::user("test"), opts).await,
        Err(CallError::InvalidInput)
    );
}

#[tokio::test]
async fn contradictory_final_tool_arguments_are_rejected() {
    let m = model(Responses);
    let wire=[
        json!({"type":"response.output_item.added","output_index":1,"item":{"type":"function_call","call_id":"t","name":"read"}}),
        json!({"type":"response.function_call_arguments.delta","output_index":1,"delta":"{}"}),
        json!({"type":"response.function_call_arguments.done","output_index":1,"arguments":"{\"file\":\"other\"}"}),
        json!({"type":"response.completed","response":{"status":"completed"}}),
    ].iter().map(|v|format!("data: {v}\n\n")).collect();
    let (a, peer) = server(&m, "200 OK", wire);
    let mut ctx = Context::user("test");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "check".into(),
        parameters: json!({"type":"object"}),
    });
    let reply = stream(&m, ctx, CallOptions::with_adapter(a)).await.unwrap();
    assert_eq!(reply.finish().await, Err(Invalid));
    peer.join().unwrap();
}

#[tokio::test]
async fn total_limits_and_temporary_service_error() {
    let m = model(Chat);
    let huge = Context::user("x".repeat(16 * 1024 * 1024));
    let mut a = HttpAdapter::api_key(&m, "dummy").unwrap();
    a.endpoint = "http://127.0.0.1:0/".into();
    assert_eq!(
        complete(&m, huge, CallOptions::with_adapter(a)).await,
        Err(CallError::Limit)
    );
    for (status, body, error) in [
        (
            "503 Unavailable",
            "transient".to_owned(),
            CallError::Unavailable,
        ),
        ("200 OK", " ".repeat(8 * 1024 * 1024 + 1), CallError::Limit),
    ] {
        let (a, peer) = server(&m, status, body);
        assert_eq!(
            complete(&m, Context::user("hi"), CallOptions::with_adapter(a)).await,
            Err(error)
        );
        peer.join().unwrap();
    }
}

async fn read_wire(api: Protocol, frames: Vec<Value>, end: bool) -> Result<Reply, CallError> {
    let m = model(api);
    let mut wire: String = frames.iter().map(|p| format!("data: {p}\n\n")).collect();
    if end && api == Chat {
        wire.push_str("data: [DONE]\n\n");
    }
    let (a, peer) = server(&m, "200 OK", wire);
    let mut ctx = Context::user("hi");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object","required":["n"]}),
    });
    let result = stream(&m, ctx, CallOptions::with_adapter(a))
        .await
        .unwrap()
        .finish()
        .await;
    peer.join().unwrap();
    result
}
#[tokio::test]
async fn parallel_chat_tools_and_thinking() {
    let frames = vec![
        json!({"choices":[{"delta":{"reasoning_content":"think"}}]}),
        json!({"choices":[{"delta":{"tool_calls":[{"index":1,"id":"b","function":{"name":"read","arguments":"{"}},{"index":0,"id":"a","function":{"name":"read","arguments":"{"}}]}}]}),
        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"n\":1}"}},{"index":1,"function":{"arguments":"\"n\":2}"}}]},"finish_reason":"tool_calls"}]}),
    ];
    let r = read_wire(Chat, frames, true).await.unwrap();
    assert_eq!(r.reasoning, "think");
    assert_eq!(r.calls.len(), 2);
    assert_eq!(r.calls[0].arguments["n"], 1);
    assert_eq!(r.calls[1].arguments["n"], 2);
}
#[tokio::test]
async fn truncated_responses_and_partial_failures_do_not_expose_tools() {
    let frames = vec![
        json!({"type":"response.reasoning_summary_text.delta","delta":"thinking"}),
        json!({"type":"response.output_item.added","output_index":0,"item":{"type":"function_call","call_id":"t","name":"read"}}),
        json!({"type":"response.function_call_arguments.delta","output_index":0,"delta":"{"}),
        json!({"type":"response.incomplete","response":{"status":"incomplete","incomplete_details":{"reason":"max_output_tokens"}}}),
    ];
    let r = read_wire(Responses, frames, false).await.unwrap();
    assert_eq!(r.stop, Stop::Length);
    assert_eq!(r.reasoning, "thinking");
    assert!(r.calls.is_empty());
    for (api, frame) in [
        (
            Chat,
            json!({"choices":[{"delta":{"content":"partial"},"finish_reason":"stop"}]}),
        ),
        (
            Responses,
            json!({"type":"response.output_text.delta","delta":"partial"}),
        ),
        (Anthropic, json!({"type":"message_start","message":{}})),
    ] {
        assert_eq!(read_wire(api, vec![frame], false).await, Err(Invalid));
    }
}

#[tokio::test]
async fn anthropic_thinking_block_is_not_answer_text() {
    let frames = vec![
        json!({"type":"message_start","message":{}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"plan"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":"answer"}}),
        json!({"type":"content_block_stop","index":1}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}}),
        json!({"type":"message_stop"}),
    ];
    let r = read_wire(Anthropic, frames, false).await.unwrap();
    assert_eq!(r.reasoning, "plan");
    assert_eq!(r.text, "answer");
}

#[tokio::test]
async fn responses_full_and_stream_reasoning_agree() {
    let full = json!({"status":"completed","output":[
        {"type":"reasoning","summary":[{"type":"summary_text","text":"summary"}],"content":[{"type":"reasoning_text","text":"plan"}]},
        {"type":"message","content":[{"type":"output_text","text":"answer"}]}
    ]});
    let (a, peer) = server(&model(Responses), "200 OK", full.to_string());
    let r = complete(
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
            json!({"type":"response.reasoning_summary_text.delta","delta":"summary"}),
            json!({"type":"response.reasoning_text.delta","delta":"plan"}),
            json!({"type":"response.output_text.delta","delta":"answer"}),
            json!({"type":"response.completed","response":{"status":"completed"}}),
        ],
        false,
    )
    .await
    .unwrap();
    assert_eq!(r, streamed);
    assert_eq!(r.reasoning, "summaryplan");
    assert_eq!(r.text, "answer");
}

#[tokio::test]
async fn anthropic_rejects_wrong_delta_and_reopening_finished_block() {
    for bad in [
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"again"}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"wrong"}}),
    ] {
        let mut frames = vec![
            json!({"type":"message_start","message":{}}),
            json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":"first"}}),
        ];
        if bad["type"] == "content_block_start" {
            frames.push(json!({"type":"content_block_stop","index":0}));
        }
        frames.extend([
            bad,
            json!({"type":"content_block_stop","index":0}),
            json!({"type":"message_delta","delta":{"stop_reason":"end_turn"}}),
            json!({"type":"message_stop"}),
        ]);
        assert_eq!(read_wire(Anthropic, frames, false).await, Err(Invalid));
    }
}

#[tokio::test]
async fn excerpts_reach_the_wire_in_order_without_assistant_metadata() {
    for api in [Chat, Responses, Anthropic] {
        let m = model(api);
        let mut ctx = Context::user("first");
        ctx.messages
            .push(Message::AssistantText(" 已获准\n".into()));
        ctx.messages.push(Message::User("next".into()));
        ctx.tools.push(Tool {
            name: "read".into(),
            description: "view".into(),
            parameters: json!({"type":"object","required":["path"]}),
        });
        for streaming in [false, true] {
            let (adapter, peer) = server(&m, "200 OK", tool_result(api, streaming));
            let opts = CallOptions::with_adapter(adapter);
            let reply = if streaming {
                stream(&m, ctx.clone(), opts)
                    .await
                    .unwrap()
                    .finish()
                    .await
                    .unwrap()
            } else {
                complete(&m, ctx.clone(), opts).await.unwrap()
            };
            assert_eq!(reply.origin(), (m.id(), api));
            let (_, body) = peer.join().unwrap();
            let wire: Value = serde_json::from_slice(&body).unwrap();
            let rows = &wire[if api == Responses {
                "input"
            } else {
                "messages"
            }];
            assert_eq!(rows.as_array().unwrap().len(), 3);
            let text = if api == Anthropic {
                json!([{"type":"text","text":" 已获准\n"}])
            } else {
                json!(" 已获准\n")
            };
            assert_eq!(rows[0]["role"], "user");
            assert_eq!(rows[1], json!({"role":"assistant","content":text}));
            assert_eq!(rows[2]["role"], "user");
        }
    }
}
mod chat_messages;
mod frames;
mod outbound;
mod request_headers;
mod response_json;
mod responses;
mod retry;
mod usage;
