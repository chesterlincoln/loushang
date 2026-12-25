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
