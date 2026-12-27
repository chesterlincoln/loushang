use loushang::ai::*;
use receive_lab::*;
use serde_json::json;
use std::sync::{Arc, mpsc};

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

fn check_result(
    model: &Model,
    case: &str,
    streaming: bool,
    result: &Result<Reply, CallError>,
    usage: &Usage,
) -> Result<Stop, CallError> {
    let expected = match case {
        "text" => Ok(Stop::Complete),
        "length" => Ok(Stop::Length),
        "tool" => Ok(Stop::ToolUse),
        "wrong" | "eof" => Err(CallError::Protocol),
        "broken" => Err(CallError::OutcomeUnknown),
        _ => panic!("未知场景"),
    };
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
