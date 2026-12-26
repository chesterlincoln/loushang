use loushang::ai::*;
use serde_json::{Value, json};

struct Plan(Vec<Part>);
#[async_trait::async_trait]
impl Adapter for Plan {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for p in &self.0 {
            out.emit(p.clone()).await?;
        }
        Ok(())
    }
}
fn model() -> Model {
    Catalog::from_json(
        &include_str!("../data/lab.json")
            .replace(r#""output": ["text"]"#, r#""output": ["text","image"]"#),
    )
    .unwrap()
    .resolve("lab/writer")
    .unwrap()
    .clone()
}
fn tools() -> Context {
    let mut ctx = Context::user("inspect");
    for name in ["read", "search"] {
        ctx.tools.push(Tool {
            name: name.into(),
            description: name.into(),
            parameters: json!({"type":"object","required":["file"]}),
        });
    }
    ctx
}
fn start(index: u32, id: &str, name: &str) -> Part {
    Part::ToolStart {
        index,
        id: id.into(),
        name: name.into(),
    }
}
fn args(index: u32, body: &str) -> Part {
    Part::Arguments {
        index,
        fragment: body.into(),
    }
}
#[tokio::test]
async fn unknown_tool_cannot_publish_its_arguments() {
    let opts = CallOptions::with_adapter(Plan(vec![
        start(7, "a", "erase"),
        args(7, r#"{"file":"private"}"#),
        Part::End(Stop::ToolUse),
    ]));
    let mut r = stream(&model(), tools(), opts).await.unwrap();
    let exposed = r.next().await.is_some();
    assert_eq!(
        (exposed, r.finish().await),
        (false, Err(CallError::Protocol))
    );
}

#[tokio::test]
async fn disallowed_tools_do_not_publish_an_identity_or_fragment() {
    for (ctx, choice) in [
        (tools(), ToolChoice::None),
        (tools(), ToolChoice::Named("search".into())),
        (Context::user("inspect"), ToolChoice::Auto),
    ] {
        let mut opts = CallOptions::with_adapter(Plan(vec![
            start(7, "a", "read"),
            args(7, "{}"),
            Part::End(Stop::Length),
        ]));
        opts.generation.tool_choice = choice;
        let mut r = stream(&model(), ctx, opts).await.unwrap();
        let exposed = r.next().await.is_some();
        assert_eq!(
            (exposed, r.finish().await),
            (false, Err(CallError::Protocol))
        );
    }
}

fn event(index: u32, id: &str, name: &str) -> Event {
    Event::ToolStarted {
        index,
        id: id.into(),
        name: name.into(),
    }
}
fn fragment(index: u32, s: &str) -> Event {
    Event::ToolFragment {
        index,
        arguments: s.into(),
    }
}
#[tokio::test]
async fn sparse_interleaving_is_observable_but_confirmed_by_id() {
    let image = Content::Image {
        media_type: "image/png".into(),
        bytes: vec![1, 2, 3],
    };
    let opts = CallOptions::with_adapter(Plan(vec![
        Part::Text("before".into()),
        start(7, "b", "search"),
        args(7, "{"),
        Part::Image(image.clone()),
        start(2, "a", "read"),
        args(2, r#"{"file":"a"}"#),
        Part::Text("after".into()),
        args(7, r#""file":"b"}"#),
        Part::End(Stop::ToolUse),
    ]));
    let mut r = stream(&model(), tools(), opts).await.unwrap();
    for expected in [
        Event::Text("before".into()),
        event(7, "b", "search"),
        fragment(7, "{"),
        Event::Image(image.clone()),
        event(2, "a", "read"),
        fragment(2, r#"{"file":"a"}"#),
        Event::Text("after".into()),
        fragment(7, r#""file":"b"}"#),
    ] {
        assert_eq!(r.next().await, Some(expected));
    }
    assert_eq!(r.next().await, None);
    let confirmed = r.finish().await.unwrap();
    assert_eq!(confirmed.text, "beforeafter");
    assert_eq!(confirmed.images, vec![image]);
    assert_eq!(confirmed.stop, Stop::ToolUse);
    assert_eq!(
        confirmed.calls,
        vec![
            ToolCall {
                id: "a".into(),
                name: "read".into(),
                arguments: json!({"file":"a"})
            },
            ToolCall {
                id: "b".into(),
                name: "search".into(),
                arguments: json!({"file":"b"})
            }
        ]
    );
}

#[tokio::test]
async fn rejected_second_identity_is_never_published() {
    for bad in [
        start(2, "a", "read"),
        start(7, "b", "search"),
        start(8, " ", "read"),
        start(9, "a\n", "read"),
        start(10, "b", "other"),
    ] {
        let mut r = stream(
            &model(),
            tools(),
            CallOptions::with_adapter(Plan(vec![start(7, "a", "read"), bad])),
        )
        .await
        .unwrap();
        assert_eq!(r.next().await, Some(event(7, "a", "read")));
        assert_eq!(r.next().await, None);
        assert_eq!(r.finish().await, Err(CallError::Protocol));
    }
}

#[tokio::test]
async fn provisional_events_are_not_a_completion_receipt() {
    for stop in [Stop::ToolUse, Stop::Length] {
        let opts = CallOptions::with_adapter(Plan(vec![
            start(2, "a", "read"),
            args(2, "{}"),
            Part::End(stop),
        ]));
        let mut r = stream(&model(), tools(), opts).await.unwrap();
        assert_eq!(r.next().await, Some(event(2, "a", "read")));
        assert_eq!(r.next().await, Some(fragment(2, "{}")));
        let result = r.finish().await;
        if stop == Stop::Length {
            let reply = result.unwrap();
            assert_eq!(reply.stop, Stop::Length);
            assert!(reply.calls.is_empty());
        } else {
            assert_eq!(result, Err(CallError::Protocol));
        }
    }
}

#[tokio::test]
async fn named_tool_with_reasoning_keeps_its_identity() {
    let mut opts = CallOptions::with_adapter(Plan(vec![
        start(5, "proposal", "read"),
        args(5, "{"),
        Part::Reasoning("thinking".into()),
        args(5, r#""file":"a"}"#),
        Part::End(Stop::ToolUse),
    ]));
    opts.generation.tool_choice = ToolChoice::Named("read".into());
    let mut r = stream(&model(), tools(), opts).await.unwrap();
    assert_eq!(r.next().await, Some(event(5, "proposal", "read")));
    assert_eq!(r.next().await, Some(fragment(5, "{")));
    assert_eq!(r.next().await, Some(Event::Reasoning("thinking".into())));
    assert_eq!(r.next().await, Some(fragment(5, r#""file":"a"}"#)));
    let result = r.finish().await.unwrap();
    assert_eq!(result.reasoning, "thinking");
    assert_eq!(result.calls[0].id, "proposal");
    assert_eq!(result.calls[0].arguments["file"], "a");
}

struct Wait;
#[async_trait::async_trait]
impl Adapter for Wait {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(start(0, "a", "read")).await?;
        std::future::pending().await
    }
}
#[tokio::test]
async fn cancel_after_identity_has_no_success() {
    let opts = CallOptions::with_adapter(Wait);
    let cancel = opts.cancellation.clone();
    let mut r = stream(&model(), tools(), opts).await.unwrap();
    assert_eq!(r.next().await, Some(event(0, "a", "read")));
    cancel.cancel();
    assert_eq!(r.finish().await, Err(CallError::Cancelled));
}

struct Ignore;
#[async_trait::async_trait]
impl Adapter for Ignore {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for p in [
            start(0, "a", "missing"),
            args(0, "{}"),
            start(2, "b", "read"),
            Part::End(Stop::Length),
        ] {
            assert_eq!(out.emit(p).await, Err(CallError::Protocol));
        }
        Ok(())
    }
}
#[tokio::test]
async fn ignored_identity_failure_still_prevents_publication() {
    let mut r = stream(&model(), tools(), CallOptions::with_adapter(Ignore))
        .await
        .unwrap();
    assert_eq!(r.next().await, None);
    assert_eq!(r.finish().await, Err(CallError::Protocol));
}

#[tokio::test]
async fn resource_limit_precedes_identity_on_next_call() {
    let mut parts: Vec<_> = (0..128)
        .map(|i| start(i, &format!("id{i}"), "read"))
        .collect();
    parts.push(start(128, "id0", "read"));
    let result = complete(&model(), tools(), CallOptions::with_adapter(Plan(parts))).await;
    assert_eq!(result, Err(CallError::Limit));
}
