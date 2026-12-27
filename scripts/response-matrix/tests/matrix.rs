use loushang::ai::*;
use receive_lab::*;
use serde_json::json;
use std::sync::{Arc, mpsc};

#[derive(Debug, PartialEq)]
enum Mark {
    Begin(String, u16),
    End(String, u16, Result<Stop, CallError>, Usage),
}
struct Audit(mpsc::Sender<Mark>);
#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        self.0
            .send(Mark::Begin(p.call_id.to_owned(), p.attempt))
            .map_err(|_| CallError::Recording)
    }
    fn finished(&self, o: Outcome<'_>) {
        let _ = self.0.send(Mark::End(
            o.call_id.to_owned(),
            o.attempts,
            o.result,
            o.usage.clone(),
        ));
    }
}

fn usages(api: Protocol, cut: bool) -> Vec<Usage> {
    let open = Usage {
        input: Some(8),
        cache_read: Some(4),
        cache_write: Some(0),
        output: Some(5),
        reasoning: Some(2),
        total: Some(17),
    };
    match api {
        Protocol::OpenAiCompletions => vec![
            Usage {
                input: Some(12),
                cache_write: Some(0),
                ..Default::default()
            },
            open,
        ],
        Protocol::OpenAiResponses if cut => vec![],
        Protocol::OpenAiResponses => vec![open],
        Protocol::AnthropicMessages => {
            let start = Usage {
                input: Some(8),
                cache_read: Some(4),
                cache_write: Some(1),
                ..Default::default()
            };
            vec![
                start.clone(),
                Usage {
                    output: Some(5),
                    ..start
                },
            ]
        }
        _ => panic!("未知协议"),
    }
}

fn check_events(events: Vec<Event>, case: &str, expected: &[Usage]) {
    let mut args = [String::new(), String::new()];
    let mut starts = vec![];
    let mut text = String::new();
    let mut updates = vec![];
    for event in events {
        match event {
            Event::Text(s) => text.push_str(&s),
            Event::ToolStarted { index, id, name } => {
                assert_eq!(name, "read");
                assert_eq!(index as usize, starts.len());
                starts.push(id);
            }
            Event::ToolFragment { index, arguments } => {
                assert!((index as usize) < starts.len());
                args[index as usize].push_str(&arguments);
            }
            Event::Usage(u) => updates.push(u),
            _ => panic!("未预期的事件"),
        }
    }
    assert_eq!(updates, expected);
    if case == "text" {
        assert!(starts.is_empty());
        assert_eq!(text, "已核对");
    } else {
        assert_eq!(starts, ["a", "b"]);
        assert_eq!(text, "");
        if case == "tool" {
            assert_eq!(
                args,
                [r#"{"file":"流式.md"}"#, r#"{"file":"GUIDE.md"}"#],
                "preview boundary"
            );
            return;
        }
        assert_eq!(args[0], r#"{"file":"说明.md"}"#);
        assert_eq!(
            args[1],
            if case == "wrong" {
                r#"{"file":7}"#
            } else {
                r#"{"file":"Cargo.toml"}"#
            }
        );
    }
}

fn expected_stop(case: &str) -> Result<Stop, CallError> {
    match case {
        "text" => Ok(Stop::Complete),
        "length" => Ok(Stop::Length),
        "tool" => Ok(Stop::ToolUse),
        "wrong" | "eof" => Err(CallError::Protocol),
        "broken" => Err(CallError::OutcomeUnknown),
        _ => panic!("未知场景"),
    }
}

fn check_result(
    model: &Model,
    case: &str,
    streaming: bool,
    result: &Result<Reply, CallError>,
    usage: &Usage,
) -> Result<Stop, CallError> {
    let expected = expected_stop(case);
    assert_eq!(
        result.as_ref().map(|r| r.stop).map_err(Clone::clone),
        expected
    );
    let mut calls = vec![];
    if case == "tool" {
        let files = if streaming {
            [("a", "流式.md"), ("b", "GUIDE.md")]
        } else {
            [("a", "完整.md"), ("b", "Cargo.lock")]
        };
        for (id, file) in files {
            calls.push(ToolCall {
                id: id.into(),
                name: "read".into(),
                arguments: json!({"file":file}),
            });
        }
    }
    assert!(for_review(result) == calls, "approval boundary");
    if let Ok(r) = result {
        assert_eq!(r.calls, calls, "reply boundary");
        assert_eq!(r.origin(), (model.id(), model.protocol()));
        assert_eq!(r.text, if case == "text" { "已核对" } else { "" });
        assert_eq!(&r.usage, usage);
        assert!(r.cost.is_none());
    }
    expected
}

async fn check(api: Protocol, case: &str, streaming: bool) -> String {
    println!("case {api} {case} {streaming}");
    let (model, ctx, mut opts) = fixture(api, case).unwrap();
    assert_eq!(model.protocol(), api);
    let caps = model.capabilities();
    assert!(caps.stream && caps.tool_use && caps.temperature);
    assert!(!caps.reasoning && !caps.structured_output && !caps.attachment);
    let (tx, rx) = mpsc::channel();
    opts.recorder = Some(Arc::new(Audit(tx)));
    let updates = usages(api, matches!(case, "broken" | "eof"));
    let usage = updates.last().cloned().unwrap_or_default();
    let mut marks = vec![];
    let mut snapshot = None;
    let result = if streaming {
        let mut s = stream(&model, ctx, opts).await.unwrap();
        let monitor = s.monitor();
        let mut events = vec![];
        while let Some(e) = s.next().await {
            events.push(e)
        }
        check_events(events, case, &updates);
        assert_eq!(monitor.snapshot().stage, Stage::Sending);
        marks.extend(rx.try_iter());
        assert!(matches!(marks.as_slice(), [Mark::Begin(_, 1)]));
        let result = s.finish().await;
        snapshot = Some(monitor.snapshot());
        result
    } else {
        complete(&model, ctx, opts).await
    };
    let expected = check_result(&model, case, streaming, &result, &usage);
    marks.extend(rx.try_iter());
    assert!(matches!(
        rx.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    let [Mark::Begin(id, 1), Mark::End(end, 1, stop, recorded)] = marks.as_slice() else {
        panic!("通知数或尝试号有误")
    };
    assert!(!id.is_empty());
    assert_eq!(id, end);
    assert_eq!(stop, &expected);
    assert_eq!(recorded, &usage);
    if let Some(s) = snapshot {
        assert_eq!(&s.call_id, id);
        assert_eq!(s.stage, Stage::Finished(expected.clone()));
        assert_eq!(s.usage, usage);
    }
    println!(
        "checked {expected:?} {:?}",
        (
            usage.input,
            usage.cache_read,
            usage.cache_write,
            usage.output,
            usage.reasoning,
            usage.total
        )
    );
    id.clone()
}

#[tokio::test]
async fn matrix() {
    let mut ids = std::collections::HashSet::new();
    for api in PROTOCOLS {
        for case in ["text", "wrong", "length", "eof", "broken", "tool"] {
            if !matches!(case, "eof" | "broken") {
                assert!(ids.insert(check(api, case, false).await));
            }
            assert!(ids.insert(check(api, case, true).await));
        }
    }
}

fn previews(case: &str) -> Vec<Event> {
    let start = |index, id: &str| Event::ToolStarted {
        index,
        id: id.into(),
        name: "read".into(),
    };
    let args = |index, s: &str| Event::ToolFragment {
        index,
        arguments: s.into(),
    };
    let mut all = vec![
        Event::Text("核".into()),
        start(7, "a"),
        args(7, r#"{"file":"乙"#),
        Event::Text("对".into()),
        start(3, "z"),
        args(3, r#"{"file":"甲"#),
        Event::Reasoning("比".into()),
        args(3, r#".md"}"#),
        Event::Text("！".into()),
        Event::Reasoning("较".into()),
        args(7, r#".md"}"#),
    ];
    all.truncate(match case {
        "cancel" => 3,
        "misplaced" | "hold" => 4,
        "half" => 10,
        _ => all.len(),
    });
    all
}

async fn batch(api: Protocol, case: &str, expected: Result<Stop, CallError>) {
    let (model, ctx, mut opts) = fixture(api, case).unwrap();
    let cancel = opts.cancellation.clone();
    let (tx, rx) = mpsc::channel();
    opts.recorder = Some(Arc::new(Audit(tx)));
    let mut pending = stream(&model, ctx.clone(), opts).await.unwrap();
    let started = std::time::Instant::now();
    let monitor = pending.monitor();
    let id = monitor.snapshot().call_id;
    let mut events = vec![];
    while let Some(event) = pending.next().await {
        events.push(event);
        if case == "cancel" && events.len() == 3 {
            cancel.cancel();
        }
    }
    assert_eq!(events, previews(case), "{api} {case}");
    assert_eq!(monitor.snapshot().stage, Stage::Sending);
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [Mark::Begin(id.clone(), 1)]
    );
    let result = pending.finish().await;
    if matches!(case, "hold" | "cancel") {
        // The server withheld the tail. Neither finish nor the connection
        // should need the four-second SDK idle timeout.
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
    }
    assert_eq!(
        result.as_ref().map(|r| r.stop).map_err(Clone::clone),
        expected
    );
    assert_eq!(monitor.snapshot().stage, Stage::Finished(expected.clone()));
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [Mark::End(id, 1, expected.clone(), Usage::default())]
    );
    assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    if expected.is_ok() {
        let read = |id: &str, file: &str| ToolCall {
            id: id.into(),
            name: "read".into(),
            arguments: json!({"file":file}),
        };
        assert_eq!(
            for_review(&result),
            [read("z", "甲.md"), read("a", "乙.md")]
        );
        let reply = result.unwrap();
        assert_eq!(reply.origin(), (model.id(), api));
        assert_eq!(reply.text, "核对！");
        assert_eq!(reply.reasoning, "比较");
        let (_, _, fresh) = fixture(api, case).unwrap();
        assert_eq!(
            complete(&model, ctx.clone(), fresh.clone()).await.unwrap(),
            reply
        );
        pair(&model, ctx, reply, fresh).await;
    } else {
        assert!(for_review(&result).is_empty());
    }
    println!("{api} {case} {} events {expected:?}", events.len());
}

fn result_for(id: &str) -> Message {
    Message::Tool {
        id: id.into(),
        content: format!("result-{id}"),
        failed: false,
    }
}

async fn pair(model: &Model, mut ctx: Context, reply: Reply, mut opts: CallOptions) {
    ctx.messages.extend([reply.into(), result_for("a")]);
    for extra in [
        vec![],
        vec![result_for("z"), result_for("a")],
        vec![result_for("z"), result_for("unknown")],
        vec![Message::User("next".into()), result_for("z")],
    ] {
        let mut invalid = ctx.clone();
        invalid.messages.extend(extra);
        let (tx, rx) = mpsc::channel();
        let mut strict = opts.clone();
        strict.recorder = Some(Arc::new(Audit(tx)));
        assert_eq!(
            complete(model, invalid, strict).await,
            Err(CallError::InvalidInput)
        );
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
    // Both follow-ups go to the same endpoint. The peer verifies IDs and values.
    let mut paired = ctx.clone();
    paired.messages.push(result_for("z"));
    check_follow_up(model, paired, opts.clone(), 0).await;
    ctx.messages.push(result_for("unknown"));
    opts.pairing = Pairing::DropUnpaired;
    check_follow_up(model, ctx, opts, 2).await;
}

async fn check_follow_up(model: &Model, ctx: Context, opts: CallOptions, repairs: usize) {
    let reply = complete(model, ctx, opts).await.unwrap();
    assert_eq!(reply.repairs, repairs);
    assert_eq!(reply.stop, Stop::Complete);
    assert_eq!(reply.text, "已核对");
}

#[tokio::test]
async fn batches() {
    for api in PROTOCOLS {
        if api == Protocol::OpenAiResponses {
            batch(api, "misplaced", Err(CallError::Protocol)).await;
            batch(api, "hold", Err(CallError::Protocol)).await;
        }
        batch(api, "half", Err(CallError::Protocol)).await;
        batch(api, "cut", Err(CallError::Protocol)).await;
        batch(api, "damaged", Err(CallError::OutcomeUnknown)).await;
        batch(api, "cancel", Err(CallError::Cancelled)).await;
        batch(api, "batch", Ok(Stop::ToolUse)).await;
    }
}

// Same replies as the unpriced matrix, now with a frozen tariff.
#[tokio::test]
async fn charges() {
    for api in PROTOCOLS {
        for case in ["tool", "broken"] {
            let pricing = json!({
                "currency":"USD", "input":1, "output":2, "cacheRead":0.25, "cacheWrite":3
            });
            let (model, ctx, mut opts) = fixture_with_pricing(api, case, Some(pricing)).unwrap();
            let (tx, mut trace) = tokio::sync::mpsc::channel(9);
            opts.trace = Some(tx);
            let mut reply = stream(&model, ctx, opts).await.unwrap();
            let watch = reply.monitor();
            let expected = usages(api, case == "broken");
            let mut updates = Vec::new();
            while let Some(event) = reply.next().await {
                if let Event::Usage(u) = event {
                    updates.push(u);
                }
            }
            assert_eq!(updates, expected);
            let final_usage = expected.last().cloned().unwrap_or_default();
            let result = reply.finish().await;
            let end = watch.snapshot();
            assert_eq!(end.usage, final_usage);
            assert_eq!(end.dropped_traces, 0);
            assert_eq!(
                result.as_ref().map(|r| r.stop).map_err(Clone::clone),
                expected_stop(case)
            );
            for stage in [
                Stage::Preparing,
                Stage::Sending,
                Stage::Finished(expected_stop(case)),
            ] {
                let Trace {
                    call_id,
                    attempt,
                    stage: actual,
                } = trace.try_recv().unwrap();
                assert_eq!(call_id, end.call_id);
                assert_eq!(attempt, 1);
                assert_eq!(actual, stage);
            }
            assert!(trace.try_recv().is_err());
            if let Ok(r) = result {
                assert_eq!(r.usage, final_usage);
                assert_eq!(r.calls.len(), 2);
                check_estimate(api, r.cost.unwrap());
            }
        }
    }
}

fn check_estimate(api: Protocol, price: Cost) {
    let writes = if api == Protocol::AnthropicMessages {
        3.
    } else {
        0.
    };
    assert_eq!(price.currency, "USD");
    for (amount, micros) in [
        (price.input, 8.),
        (price.output, 10.),
        (price.cache_read, 1.),
        (price.cache_write, writes),
        (price.total, 19. + writes),
    ] {
        assert!((amount * 1e6 - micros).abs() < 1e-10);
    }
}
