use loushang::{
    ai::*,
    harness::model_input::{Error, Projection},
};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn model() -> Model {
    Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

// 合成输入只验证投影边界，不要求这些极端历史能通过 SDK 的发送预检。
fn capture(context: &Context, schema: Option<&Value>, body: &Value) -> Result<Projection, Error> {
    let model = model();
    Projection::capture(
        Request {
            model: &model,
            context,
            generation: &Generation::default(),
            streaming: false,
            schema,
        },
        Prepared {
            call_id: "edge",
            attempt: 1,
            model: model.id(),
            body,
        },
    )
}

fn tool(i: usize) -> Tool {
    Tool {
        name: format!("lookup_{i}"),
        description: "查找".into(),
        parameters: json!({"type":"object"}),
    }
}

fn call(i: usize) -> ToolCall {
    ToolCall {
        id: format!("call_{i}"),
        name: "lookup_0".into(),
        arguments: json!({"page":i}),
    }
}

struct Seed;

#[async_trait::async_trait]
impl Adapter for Seed {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({}))
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("已查找".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

async fn reply() -> Reply {
    complete(
        &model(),
        Context::user("查找"),
        CallOptions::with_adapter(Seed),
    )
    .await
    .unwrap()
}

fn check_list(path: &str, input: impl Fn(usize) -> Context) {
    let at_limit = capture(&input(8192), None, &Value::Null).unwrap();
    let logical: Value = serde_json::from_slice(at_limit.logical()).unwrap();
    assert_eq!(
        logical.pointer(path).unwrap().as_array().unwrap().len(),
        8192,
        "{path}"
    );
    assert_eq!(
        capture(&input(8193), None, &Value::Null).unwrap_err(),
        Error::Limit,
        "{path}"
    );
}

#[test]
fn tool_and_per_message_content_limits() {
    check_list("/tools", |n| Context {
        tools: (0..n).map(tool).collect(),
        ..Context::user("查找")
    });
    check_list("/messages/1/content", |n| Context {
        messages: vec![
            Message::UserContent(vec![Content::Text("第一页".into())]),
            Message::UserContent(vec![Content::Text("其他页".into()); n]),
        ],
        ..Context::default()
    });
}

#[tokio::test]
async fn call_and_image_limits_are_per_reply() {
    let mut first = reply().await;
    first.calls.push(call(0));
    first.stop = Stop::ToolUse;
    first.images.push(Content::Image {
        media_type: "image/png".into(),
        bytes: vec![1],
    });
    let history = |second: Reply| Context {
        messages: vec![first.clone().into(), second.into()],
        ..Context::default()
    };
    check_list("/messages/1/calls", |n| {
        let mut second = first.clone();
        second.calls = (1..=n).map(call).collect();
        history(second)
    });
    check_list("/messages/1/images", |n| {
        let mut second = first.clone();
        second.calls = vec![call(1)];
        second.images = vec![first.images[0].clone(); n];
        history(second)
    });
}

#[tokio::test]
async fn every_tool_and_history_argument_shares_the_schema_and_body_budget() {
    // 每个原始值大小不同，可发现漏计一个值并重复计算另一个值的错误。
    // 32768 + 49152 + 65536 + 114683 + 2 + 3 = 262144。对象键不占节点。
    let large = |nodes: usize| json!({"items": vec![Value::Null; nodes - 2]});
    let mut previous = reply().await;
    previous.stop = Stop::ToolUse;
    previous.calls = vec![call(0), call(1)];
    previous.calls[0].arguments = large(32768);
    previous.calls[1].arguments = large(49152);
    let mut context = Context {
        messages: vec![previous.into()],
        tools: vec![tool(0), tool(1)],
        ..Context::default()
    };
    context.tools[0].parameters = large(65536);
    context.tools[1].parameters = large(114683);
    let schema = json!({"type":"object"});
    let body = json!({"wire":true, "attempt":1});
    assert!(capture(&context, Some(&schema), &body).is_ok());
    context.tools[1].parameters["items"]
        .as_array_mut()
        .unwrap()
        .push(Value::Null);
    assert_eq!(
        capture(&context, Some(&schema), &body).unwrap_err(),
        Error::Limit
    );
}

#[test]
fn same_sdk_repeats_exact_bytes_for_nested_values_and_escaped_text() {
    let project = || {
        let raw = json!({"z":["\n\"\\", -0.0, u64::MAX], "a":{"页码":1.25e-17}});
        let mut context = Context::user("第\n一页\t\"");
        context.tools.push(Tool {
            parameters: raw.clone(),
            ..tool(0)
        });
        let projection = capture(&context, Some(&raw), &raw).unwrap();
        assert_eq!(projection.prepared(), serde_json::to_vec(&raw).unwrap());
        projection
    };
    let first = project();
    let second = project();
    assert_eq!(first.logical(), second.logical());
    assert_eq!(first.prepared(), second.prepared());
    assert_eq!(first.logical_digest(), second.logical_digest());
    assert_eq!(first.prepared_digest(), second.prepared_digest());
}

#[derive(Default)]
struct Log {
    prepared: u16,
    records: Vec<(String, u16, Result<(), Error>)>,
    sent: Vec<Value>,
    ends: Vec<(String, u16, Result<Stop, CallError>)>,
}

struct Transport {
    log: Arc<Mutex<Log>>,
    oversized_at: Option<u16>,
}

#[async_trait::async_trait]
impl Adapter for Transport {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        let mut log = self.log.lock().unwrap();
        log.prepared += 1;
        if self.oversized_at == Some(log.prepared) {
            // 根至叶共 81 个值，独立于逻辑输入触发 Limit。
            return Ok((0..80).fold(Value::Null, |child, _| Value::Array(vec![child])));
        }
        Ok(json!({"attempt":log.prepared}))
    }

    async fn send(&self, body: &Value, _: &Output) -> Result<(), CallError> {
        self.log.lock().unwrap().sent.push(body.clone());
        Err(CallError::Unavailable)
    }
}

struct Gate {
    log: Arc<Mutex<Log>>,
    cancel: Option<Cancellation>,
}

#[async_trait::async_trait]
impl Recorder for Gate {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        panic!("expected record_attempt")
    }

    async fn record_attempt(
        &self,
        request: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        let id = prepared.call_id.to_owned();
        let attempt = prepared.attempt;
        let result = Projection::capture(request, prepared).map(|_| ());
        let accepted = result.is_ok();
        self.log.lock().unwrap().records.push((id, attempt, result));
        if !accepted {
            return Err(CallError::Recording);
        }
        if let Some(token) = &self.cancel {
            token.cancel();
        }
        Ok(())
    }

    fn finished(&self, outcome: Outcome<'_>) {
        self.log.lock().unwrap().ends.push((
            outcome.call_id.into(),
            outcome.attempts,
            outcome.result,
        ));
    }
}

#[tokio::test]
async fn a_limit_on_first_or_retried_preparation_vetoes_send_and_all_further_retries() {
    for rejected in [1, 2] {
        let log = Arc::new(Mutex::new(Log::default()));
        let mut options = CallOptions::with_adapter(Transport {
            log: log.clone(),
            oversized_at: Some(rejected),
        });
        options.max_attempts = 3;
        options.recorder = Some(Arc::new(Gate {
            log: log.clone(),
            cancel: None,
        }));
        let result = stream(&model(), Context::user("查找"), options)
            .await
            .unwrap()
            .finish()
            .await;
        assert_eq!(result.unwrap_err(), CallError::Recording);
        let log = log.lock().unwrap();
        let id = log.records[0].0.clone();
        let mut expected = Vec::new();
        if rejected == 2 {
            expected.push((id.clone(), 1, Ok(())));
            assert_eq!(log.sent, [json!({"attempt":1})]);
        } else {
            assert!(log.sent.is_empty());
        }
        expected.push((id.clone(), rejected, Err(Error::Limit)));
        assert_eq!(log.records, expected);
        assert_eq!(log.prepared, rejected);
        assert_eq!(log.ends, [(id, rejected, Err(CallError::Recording))]);
    }
}

#[tokio::test]
async fn cancelling_inside_a_successful_capture_callback_prevents_send() {
    let log = Arc::new(Mutex::new(Log::default()));
    let mut options = CallOptions::with_adapter(Transport {
        log: log.clone(),
        oversized_at: None,
    });
    options.max_attempts = 3;
    options.recorder = Some(Arc::new(Gate {
        log: log.clone(),
        cancel: Some(options.cancellation.clone()),
    }));
    let result = complete(&model(), Context::user("查找"), options).await;
    assert_eq!(result.unwrap_err(), CallError::Cancelled);
    let log = log.lock().unwrap();
    let id = log.records[0].0.clone();
    assert_eq!(log.records, [(id.clone(), 1, Ok(()))]);
    assert_eq!(log.prepared, 1);
    assert!(log.sent.is_empty());
    assert_eq!(log.ends, [(id, 1, Err(CallError::Cancelled))]);
}

#[tokio::test]
async fn explicit_null_schema_is_rejected_before_the_recorder_or_transport() {
    let mut source: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    source["bindings"][0]["capabilities"]["structuredOutput"] = json!(true);
    let catalog = Catalog::from_json(&source.to_string()).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let log = Arc::new(Mutex::new(Log::default()));
    let options = || {
        let mut options = CallOptions::with_adapter(Transport {
            log: log.clone(),
            oversized_at: None,
        });
        options.recorder = Some(Arc::new(Gate {
            log: log.clone(),
            cancel: None,
        }));
        options
    };
    let result = complete_structured(model, Context::user("输出"), Value::Null, options()).await;
    assert!(matches!(result, Err(CallError::InvalidInput)));
    {
        let log = log.lock().unwrap();
        assert_eq!(log.prepared, 0);
        assert!(log.records.is_empty() && log.sent.is_empty());
    }
    let result = complete_structured(
        model,
        Context::user("输出"),
        json!({"type":"object"}),
        options(),
    )
    .await;
    assert!(matches!(result, Err(CallError::Unavailable)));
    let log = log.lock().unwrap();
    assert!(!log.records.is_empty() && !log.sent.is_empty());
}

#[test]
fn base64_padding_counts_toward_the_limit() {
    let mut c = Context::default();
    c.messages
        .push(Message::UserContent(vec![Content::Attachment {
            media_type: "application/octet-stream".into(),
            bytes: vec![],
        }]));
    let head = capture(&c, None, &Value::Null).unwrap().logical().len();
    let groups = (32 * 1024 * 1024 - head) / 4;
    let media = |c: &mut Context, n| {
        c.messages[0] = Message::UserContent(vec![Content::Attachment {
            media_type: "application/octet-stream".into(),
            bytes: vec![255; n],
        }]);
        capture(c, None, &Value::Null)
    };
    let accepted = media(&mut c, 3 * groups).unwrap();
    assert_eq!(accepted.logical().len(), head + 4 * groups);
    drop(accepted);
    assert_eq!(media(&mut c, 3 * groups + 1).unwrap_err(), Error::Limit);
}
