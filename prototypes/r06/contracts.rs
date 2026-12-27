//! Black-box consumer. Only results returned by finish are eligible for review.
use loushang::ai::*;
use receive_lab::{PROTOCOLS, fixture, for_review};
use serde_json::json;
use std::sync::{Arc, mpsc};

#[derive(Debug, PartialEq)]
enum Mark {
    Begin(String, u16),
    End(String, u16, Result<Stop, CallError>),
}

struct Audit(mpsc::Sender<Mark>);

#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.0
            .send(Mark::Begin(p.call_id.into(), p.attempt))
            .map_err(|_| CallError::Recording)
    }

    fn finished(&self, o: Outcome<'_>) {
        let _ = self
            .0
            .send(Mark::End(o.call_id.into(), o.attempts, o.result));
    }
}

fn start(index: u32, id: &str) -> Event {
    Event::ToolStarted {
        index,
        id: id.into(),
        name: "read".into(),
    }
}

fn fragment(index: u32, args: &str) -> Event {
    Event::ToolFragment {
        index,
        arguments: args.into(),
    }
}

fn preview(case: &str) -> Vec<Event> {
    let mut events = vec![
        Event::Text("核".into()),
        start(7, "a"),
        fragment(7, r#"{"file":"乙"#),
        Event::Text("对".into()),
    ];
    if case != "misplaced" {
        events.extend([
            start(3, "z"),
            fragment(3, r#"{"file":"甲"#),
            Event::Reasoning("比".into()),
            fragment(3, r#".md"}"#),
            Event::Text("！".into()),
            Event::Reasoning("较".into()),
        ]);
        if case != "half" {
            events.push(fragment(7, r#".md"}"#));
        }
    }
    events
}

fn call(id: &str, file: &str) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "read".into(),
        arguments: json!({"file":file}),
    }
}

async fn check(api: Protocol, case: &str, expected: Result<Stop, CallError>) {
    let (model, ctx, mut opts) = fixture(api, case).unwrap();
    assert_eq!(model.protocol(), api);
    let (tx, rx) = mpsc::channel();
    opts.recorder = Some(Arc::new(Audit(tx)));
    let mut stream = stream(&model, ctx.clone(), opts).await.unwrap();
    let monitor = stream.monitor();
    let id = monitor.snapshot().call_id;
    let mut events = vec![];
    while let Some(event) = stream.next().await {
        events.push(event);
    }
    assert_eq!(events, preview(case), "{api} {case}");
    assert_eq!(monitor.snapshot().stage, Stage::Sending);
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [Mark::Begin(id.clone(), 1)]
    );
    let result = stream.finish().await;
    assert_eq!(
        result.as_ref().map(|r| r.stop).map_err(Clone::clone),
        expected
    );
    assert_eq!(monitor.snapshot().stage, Stage::Finished(expected.clone()));
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [Mark::End(id, 1, expected.clone())]
    );
    assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    if expected.is_ok() {
        assert_eq!(
            for_review(&result),
            [call("z", "甲.md"), call("a", "乙.md")]
        );
        let reply = result.unwrap();
        assert_eq!(reply.origin(), (model.id(), api));
        assert_eq!(reply.text, "核对！");
        assert_eq!(reply.reasoning, "比较");
        let (_, _, fresh) = fixture(api, case).unwrap();
        let full = complete(&model, ctx.clone(), fresh.clone()).await.unwrap();
        assert_eq!(reply, full);
        check_pairing(&model, ctx, reply, fresh).await;
    } else {
        assert!(for_review(&result).is_empty());
    }
    println!("checked {api} {case} {expected:?} {}", events.len());
}

fn result(id: &str) -> Message {
    Message::Tool {
        id: id.into(),
        content: format!("result-{id}"),
        failed: false,
    }
}

async fn check_pairing(model: &Model, mut ctx: Context, reply: Reply, options: CallOptions) {
    ctx.messages.push(reply.into());
    ctx.messages.push(result("a"));
    for extra in [
        vec![],
        vec![result("z"), result("a")],
        vec![result("z"), result("unknown")],
        vec![Message::User("next".into()), result("z")],
    ] {
        let mut invalid = ctx.clone();
        invalid.messages.extend(extra);
        let (tx, rx) = mpsc::channel();
        let mut opts = options.clone();
        opts.recorder = Some(Arc::new(Audit(tx)));
        assert_eq!(
            complete(model, invalid, opts).await,
            Err(CallError::InvalidInput)
        );
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
    ctx.messages.push(result("z"));
    let prepared = options
        .adapter
        .unwrap()
        .prepare(Request {
            model,
            context: &ctx,
            generation: &options.generation,
            streaming: false,
            schema: None,
        })
        .unwrap();
    let body = &prepared["body"];
    for (i, id) in ["a", "z"].into_iter().enumerate() {
        let (entry, key, value) = match model.protocol() {
            Protocol::OpenAiCompletions => (&body["messages"][2 + i], "tool_call_id", "content"),
            Protocol::OpenAiResponses => (&body["input"][4 + i], "call_id", "output"),
            Protocol::AnthropicMessages => {
                (&body["messages"][2]["content"][i], "tool_use_id", "content")
            }
            _ => panic!("unexpected protocol"),
        };
        assert_eq!(entry[key], id);
        assert_eq!(entry[value], format!("result-{id}"));
    }
}

#[tokio::test]
async fn matrix() {
    for api in PROTOCOLS {
        if api == Protocol::OpenAiResponses {
            check(api, "misplaced", Err(CallError::Protocol)).await;
        }
        check(api, "half", Err(CallError::Protocol)).await;
        check(api, "eof", Err(CallError::Protocol)).await;
        check(api, "broken", Err(CallError::OutcomeUnknown)).await;
        check(api, "ok", Ok(Stop::ToolUse)).await;
    }
}
