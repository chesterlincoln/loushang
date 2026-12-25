use loushang::ai::*;
use serde_json::{Value, json};

struct Script(Vec<Part>);

#[async_trait::async_trait]
impl Adapter for Script {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"id":r.model.id().to_string(), "stream":r.streaming,"schema":r.schema}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for part in &self.0 {
            out.emit(part.clone()).await?;
        }
        Ok(())
    }
}

fn model() -> Model {
    Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone()
}

fn words() -> CallOptions {
    CallOptions::with_adapter(Script(vec![
        Part::Text("南".into()),
        Part::Text("京".into()),
        Part::Usage(Usage {
            output: Some(2),
            ..Usage::default()
        }),
        Part::End(Stop::Complete),
    ]))
}

#[tokio::test]
async fn consumers_can_drain_events_or_request_just_the_result() {
    let m = model();
    let mut incoming = stream(&m, Context::user("江苏省会？"), words())
        .await
        .unwrap();
    assert_eq!(incoming.next().await, Some(Event::Text("南".into())));
    let answer = incoming.finish().await.unwrap();
    assert_eq!(answer.model, *m.id());
    assert_eq!(answer.text, "南京");
    assert_eq!(answer.usage.output, Some(2));
    assert_eq!(
        answer,
        complete(&m, Context::user("江苏省会？"), words())
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn silent_eof_cannot_promote_a_partial_answer() {
    let opts = CallOptions::with_adapter(Script(vec![Part::Text("partial".into())]));
    let mut stream = stream(&model(), Context::user("hello"), opts)
        .await
        .unwrap();
    assert_eq!(stream.next().await, Some(Event::Text("partial".into())));
    assert_eq!(stream.finish().await, Err(CallError::Protocol));
}

#[tokio::test]
async fn cancellation_before_start_is_observable() {
    let opts = words();
    opts.cancellation.cancel();
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Cancelled)
    );
}

#[tokio::test]
async fn tool_input_is_assembled_before_delivery() {
    let script = Script(vec![
        Part::ToolStart {
            index: 0,
            id: "A".into(),
            name: "read".into(),
        },
        Part::Arguments {
            index: 0,
            fragment: "{\"file\":".into(),
        },
        Part::Arguments {
            index: 0,
            fragment: "\"lib.rs\"}".into(),
        },
        Part::End(Stop::ToolUse),
    ]);
    let mut ctx = Context::user("查看文件");
    ctx.tools.push(Tool{name:"read".into(),description:"查看".into(),parameters:json!({"type":"object","required":["file"],"properties":{"file":{"type":"string"}}})});
    let reply = complete(&model(), ctx, CallOptions::with_adapter(script))
        .await
        .unwrap();
    assert_eq!(reply.stop, Stop::ToolUse);
    assert_eq!(
        reply.calls,
        vec![ToolCall {
            id: "A".into(),
            name: "read".into(),
            arguments: json!({"file":"lib.rs"})
        }]
    );
}

#[tokio::test]
async fn structured_answers_must_conform() {
    let schema =
        json!({"type":"object","properties":{"count":{"type":"integer"}},"required":["count"]});
    for (body, ok) in [(r#"{"count":2}"#, true), (r#"{"count":false}"#, false)] {
        let opts = CallOptions::with_adapter(Script(vec![
            Part::Text(body.into()),
            Part::End(Stop::Complete),
        ]));
        let result =
            complete_structured(&model(), Context::user("数量"), schema.clone(), opts).await;
        if ok {
            assert_eq!(result.unwrap().value["count"], 2);
        } else {
            assert_eq!(result.err(), Some(CallError::InvalidOutput));
        }
    }
}

#[derive(Default)]
struct Reject(std::sync::atomic::AtomicUsize);
#[async_trait::async_trait]
impl Recorder for Reject {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        assert_eq!(request.attempt, 1);
        assert_eq!(request.body["stream"], false);
        assert!(!request.call_id.is_empty());
        Err(CallError::Recording)
    }
    fn finished(&self, o: Outcome<'_>) {
        assert_eq!(o.result, Err(CallError::Recording));
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}
struct NoSend;
#[async_trait::async_trait]
impl Adapter for NoSend {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"stream":r.streaming}))
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("uncommitted request")
    }
}
#[tokio::test]
async fn recorder_failure_prevents_send() {
    let mut opts = CallOptions::with_adapter(NoSend);
    let reject = std::sync::Arc::new(Reject::default());
    opts.recorder = Some(reject.clone());
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Recording)
    );
    assert_eq!(reject.0.load(std::sync::atomic::Ordering::Relaxed), 1);
}
#[tokio::test]
async fn malformed_schema_is_input_error() {
    let result = complete_structured(
        &model(),
        Context::user("hi"),
        json!({"type":"not-a-type"}),
        CallOptions::with_adapter(NoSend),
    )
    .await;
    assert_eq!(result.err(), Some(CallError::InvalidInput));
}

type Receipt = (Result<Stop, CallError>, Option<u64>);
#[derive(Default)]
struct Outcomes(std::sync::Mutex<Vec<Receipt>>);
#[async_trait::async_trait]
impl Recorder for Outcomes {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }
    fn finished(&self, o: Outcome<'_>) {
        self.0.lock().unwrap().push((o.result, o.usage.output));
    }
}
#[tokio::test]
async fn single_outcome_after_use_or_interruption() {
    let outcomes = std::sync::Arc::new(Outcomes::default());
    for mut opts in [words(), CallOptions::with_adapter(Script(vec![]))] {
        opts.recorder = Some(outcomes.clone());
        let _ = complete(&model(), Context::user("hi"), opts).await;
    }
    assert_eq!(
        *outcomes.0.lock().unwrap(),
        [
            (Ok(Stop::Complete), Some(2)),
            (Err(CallError::Protocol), None)
        ]
    );
}

#[tokio::test]
async fn notify_only_after_start_and_after_validation_or_abandonment() {
    let audit = std::sync::Arc::new(Outcomes::default());
    let observing = |mut o: CallOptions| {
        o.recorder = Some(audit.clone());
        o
    };
    let m = model();
    let ctx = Context::user("hi");
    let cancelled = observing(words());
    cancelled.cancellation.cancel();
    assert_eq!(
        complete(&m, ctx.clone(), cancelled).await,
        Err(CallError::Cancelled)
    );
    assert!(
        complete_structured(&m, ctx.clone(), json!({"type":"bad"}), observing(words()))
            .await
            .is_err()
    );
    assert!(audit.0.lock().unwrap().is_empty());
    assert_eq!(
        complete_structured(
            &m,
            ctx.clone(),
            json!({"type":"object"}),
            observing(words())
        )
        .await
        .err(),
        Some(CallError::InvalidOutput)
    );
    let mut events = stream(&m, ctx.clone(), observing(words())).await.unwrap();
    while events.next().await.is_some() {}
    drop(events);
    let opts = observing(words());
    let cancel = opts.cancellation.clone();
    let mut events = stream(&m, ctx, opts).await.unwrap();
    while events.next().await.is_some() {}
    cancel.cancel();
    assert_eq!(events.finish().await, Err(CallError::Cancelled));
    let entries = audit.0.lock().unwrap();
    assert!(entries.iter().all(|entry| entry.1 == Some(2)));
    assert_eq!(
        entries.iter().map(|e| e.0.clone()).collect::<Vec<_>>(),
        vec![
            Err(CallError::InvalidOutput),
            Err(CallError::Cancelled),
            Err(CallError::Cancelled)
        ]
    );
}

#[tokio::test]
async fn early_drop_has_one_cancelled_outcome() {
    let audit = std::sync::Arc::new(Outcomes::default());
    let mut opts = words();
    opts.recorder = Some(audit.clone());
    let mut reply = stream(&model(), Context::user("hi"), opts).await.unwrap();
    let _ = reply.next().await;
    drop(reply);
    let entries = audit.0.lock().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0, Err(CallError::Cancelled));
}
fn with_tools() -> Context {
    let mut ctx = Context::user("read files");
    ctx.tools.push(Tool{
        name:"read".into(),description:"read".into(),
        parameters:json!({"type":"object","properties":{"file":{"type":"string"}},"required":["file"]})
    });
    ctx
}
fn call(index: u32, id: &str) -> Part {
    Part::ToolStart {
        index,
        id: id.into(),
        name: "read".into(),
    }
}
fn arg(index: u32, fragment: &str) -> Part {
    Part::Arguments {
        index,
        fragment: fragment.into(),
    }
}
fn scripted(parts: Vec<Part>) -> CallOptions {
    CallOptions::with_adapter(Script(parts))
}

#[tokio::test]
async fn interleaved_calls_are_ordered_and_repair_is_explicit() {
    let opts = scripted(vec![
        call(0, "a"),
        arg(0, r#"{"file":"#),
        call(1, "b"),
        arg(1, r#"{"file":"b.txt"}"#),
        arg(0, r#""a.txt"}"#),
        Part::End(Stop::ToolUse),
    ]);
    let m = model();
    let mut history = with_tools();
    let reply = complete(&m, history.clone(), opts).await.unwrap();
    assert_eq!(reply.calls[0].arguments["file"], "a.txt");
    assert_eq!(reply.calls[1].arguments["file"], "b.txt");
    history.messages.push(reply.into());
    history.messages.push(Message::Tool {
        id: "a".into(),
        content: "A".into(),
        failed: false,
    });
    assert_eq!(
        complete(&m, history.clone(), CallOptions::with_adapter(NoSend)).await,
        Err(CallError::InvalidInput)
    );
    let mut repair = words();
    repair.pairing = Pairing::DropUnpaired;
    assert_eq!(
        complete(&m, history.clone(), repair).await.unwrap().repairs,
        1
    );
    history.messages.push(Message::Tool {
        id: "b".into(),
        content: "B".into(),
        failed: false,
    });
    assert_eq!(
        complete(&m, history.clone(), words())
            .await
            .unwrap()
            .repairs,
        0
    );
    history
        .messages
        .push(history.messages.last().unwrap().clone());
    assert_eq!(
        complete(&m, history, CallOptions::with_adapter(NoSend)).await,
        Err(CallError::InvalidInput)
    );
}

#[tokio::test]
async fn incomplete_untrusted_tools_and_extra_parts_never_succeed() {
    let end = Part::End(Stop::ToolUse);
    let good = arg(0, r#"{"file":"ok"}"#);
    for parts in [
        vec![call(0, "a"), arg(0, "{"), end.clone()],
        vec![call(0, "a"), arg(0, "[]"), end.clone()],
        vec![call(0, "a"), arg(0, "{}"), end.clone()],
        vec![
            call(0, "a"),
            good.clone(),
            call(1, "a"),
            arg(1, r#"{"file":"x"}"#),
            end.clone(),
        ],
        vec![call(0, "a"), good.clone(), end.clone(), end.clone()],
        vec![call(0, "a"), good, end, Part::Text("after".into())],
    ] {
        assert_eq!(
            complete(&model(), with_tools(), scripted(parts)).await,
            Err(CallError::Protocol)
        );
    }
}

#[tokio::test]
async fn length_retains_text_but_never_exposes_calls_or_structured_success() {
    let partial = scripted(vec![
        Part::Text("start".into()),
        call(0, "a"),
        arg(0, "{"),
        Part::End(Stop::Length),
    ]);
    let answer = complete(&model(), with_tools(), partial).await.unwrap();
    assert_eq!(answer.stop, Stop::Length);
    assert!(answer.calls.is_empty());
    assert_eq!(answer.text, "start");
    let opts = scripted(vec![Part::Text("{}".into()), Part::End(Stop::Length)]);
    assert_eq!(
        complete_structured(
            &model(),
            Context::user("data"),
            json!({"type":"object"}),
            opts
        )
        .await
        .err(),
        Some(CallError::Truncated)
    );
}

#[tokio::test]
async fn usage_snapshots_count_reasoning_once_and_handle_missing_price() {
    for writes in [0, 5] {
        let opts = scripted(vec![
            Part::Usage(Usage {
                input: Some(10),
                cache_read: Some(1),
                ..Default::default()
            }),
            Part::Usage(Usage {
                output: Some(2),
                input: Some(10),
                reasoning: Some(1),
                ..Default::default()
            }),
            Part::Reasoning("private".into()),
            Part::Text("x".into()),
            Part::Usage(Usage {
                output: Some(5),
                reasoning: Some(2),
                cache_write: Some(writes),
                ..Default::default()
            }),
            Part::End(Stop::Complete),
        ]);
        let r = complete(&model(), Context::user("hi"), opts).await.unwrap();
        assert_eq!(r.usage.input, Some(10));
        assert_eq!(r.usage.reasoning, Some(2));
        assert_eq!(r.usage.output, Some(5));
        assert_eq!(r.reasoning, "private");
        if writes == 0 {
            let cost = r.cost.unwrap();
            assert_eq!(cost.currency, "USD");
            assert!((cost.total - (10. * 0.435 + 0.003625 + 5. * 0.87) / 1e6).abs() < 1e-14);
        } else {
            assert!(r.cost.is_none());
        }
    }
}

#[tokio::test]
async fn complete_works_without_streaming_and_unsupported_inputs_fail_closed() {
    let offline = include_str!("../data/lab.json").replace("\"stream\": true", "\"stream\": false");
    let c = Catalog::from_json(&offline).unwrap();
    let m = c.resolve("lab:west:writer").unwrap();
    let ctx = Context::user("hi");
    assert_eq!(
        complete(m, ctx.clone(), words()).await.unwrap().text,
        "南京"
    );
    assert_eq!(
        stream(m, ctx.clone(), CallOptions::with_adapter(NoSend))
            .await
            .err(),
        Some(CallError::Unsupported)
    );
    let mut opts = CallOptions::with_adapter(NoSend);
    opts.generation.reasoning = Reasoning::Enabled;
    assert_eq!(complete(m, ctx, opts).await, Err(CallError::Unsupported));
    let mut ctx = Context::user("see");
    ctx.messages.push(Message::UserContent(vec![Content::Image {
        media_type: "image/png".into(),
        bytes: vec![1],
    }]));
    assert_eq!(
        complete(m, ctx, CallOptions::with_adapter(NoSend)).await,
        Err(CallError::Unsupported)
    );
}

#[tokio::test]
async fn usage_before_abrupt_eof_is_retained_in_outcome() {
    let audit = std::sync::Arc::new(Outcomes::default());
    let mut opts = scripted(vec![Part::Usage(Usage {
        output: Some(3),
        ..Default::default()
    })]);
    opts.recorder = Some(audit.clone());
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Protocol)
    );
    assert_eq!(
        *audit.0.lock().unwrap(),
        [(Err(CallError::Protocol), Some(3))]
    );
}

#[tokio::test]
async fn finish_without_polling_any_events_and_byte_limit() {
    let mut parts = vec![Part::Text("a".into()); 256];
    parts.push(Part::End(Stop::Complete));
    let r = stream(&model(), Context::user("hi"), scripted(parts))
        .await
        .unwrap()
        .finish()
        .await
        .unwrap();
    assert_eq!(r.text, "a".repeat(256));
    let opts = scripted(vec![
        Part::Text("a".repeat(1024 * 1024 + 1)),
        Part::End(Stop::Complete),
    ]);
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Limit)
    );
}

struct InvalidAdapter;
#[async_trait::async_trait]
impl Adapter for InvalidAdapter {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Err(CallError::Unsupported)
    }
    async fn send(&self, _: &Value, _: &Output) -> Result<(), CallError> {
        panic!("invalid request")
    }
}
#[tokio::test]
async fn prepare_rejection_does_not_start_call() {
    let audit = std::sync::Arc::new(Outcomes::default());
    let mut opts = CallOptions::with_adapter(InvalidAdapter);
    opts.recorder = Some(audit.clone());
    assert_eq!(
        complete(&model(), Context::user("hi"), opts).await,
        Err(CallError::Unsupported)
    );
    assert!(audit.0.lock().unwrap().is_empty());
}

#[tokio::test]
async fn reject_too_many_calls_or_oversize_arguments() {
    let batch = (0..129).map(|i| call(i, &format!("id{i}"))).collect();
    for parts in [
        batch,
        vec![call(0, "a"), arg(0, &" ".repeat(256 * 1024 + 1))],
    ] {
        assert_eq!(
            complete(&model(), with_tools(), scripted(parts)).await,
            Err(CallError::Limit)
        );
    }
}

#[tokio::test]
async fn repeated_history_call_ids_are_invalid_even_in_repair_mode() {
    let mut history = with_tools();
    let reply = complete(
        &model(),
        history.clone(),
        scripted(vec![
            call(0, "a"),
            arg(0, r#"{"file":"a"}"#),
            Part::End(Stop::ToolUse),
        ]),
    )
    .await
    .unwrap();
    history.messages.push(reply.clone().into());
    history.messages.push(reply.into());
    let mut options = CallOptions::with_adapter(NoSend);
    options.pairing = Pairing::DropUnpaired;
    assert_eq!(
        complete(&model(), history, options).await,
        Err(CallError::InvalidInput)
    );
}

#[tokio::test]
async fn unknown_cache_usage_is_distinct_from_zero() {
    for read in [None, Some(0)] {
        for write in [None, Some(0), Some(1)] {
            let opts = scripted(vec![
                Part::Text("x".into()),
                Part::Usage(Usage {
                    input: Some(2),
                    output: Some(1),
                    cache_read: read,
                    cache_write: write,
                    ..Default::default()
                }),
                Part::End(Stop::Complete),
            ]);
            let reply = complete(&model(), Context::user("hi"), opts).await.unwrap();
            if read == Some(0) && write == Some(0) {
                let c = reply.cost.unwrap();
                assert_eq!(c.cache_read, 0.);
                assert_eq!(c.cache_write, 0.);
                assert!((c.total - (2. * 0.435 + 0.87) / 1e6).abs() < 1e-14);
            } else {
                assert!(reply.cost.is_none());
            }
        }
    }
}
