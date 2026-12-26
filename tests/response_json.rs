use loushang::ai::*;
use serde_json::{Value, json};
struct SendJson {
    tool: bool,
    body: &'static str,
}
#[async_trait::async_trait]
impl Adapter for SendJson {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if self.tool {
            out.emit(Part::ToolStart {
                index: 0,
                id: "c1".into(),
                name: "read".into(),
            })
            .await?;
            for chunk in self.body.as_bytes().chunks(3) {
                out.emit(Part::Arguments {
                    index: 0,
                    fragment: std::str::from_utf8(chunk).unwrap().into(),
                })
                .await?;
            }
            out.emit(Part::End(Stop::ToolUse)).await
        } else {
            out.emit(Part::Text(self.body.into())).await?;
            out.emit(Part::End(Stop::Complete)).await
        }
    }
}
fn model() -> Model {
    Catalog::from_json(
        &include_str!("../data/lab.json")
            .replace("\"structuredOutput\": false", "\"structuredOutput\": true"),
    )
    .unwrap()
    .resolve("lab/writer")
    .unwrap()
    .clone()
}
fn tools() -> Context {
    let mut ctx = Context::user("test");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object","required":["path"]}),
    });
    ctx
}
#[tokio::test]
async fn never_confirm_ambiguous_arguments() {
    let body = r#"{"path":"one","pa\u0074h":"two"}"#;
    let r = complete(
        &model(),
        tools(),
        CallOptions::with_adapter(SendJson { body, tool: true }),
    )
    .await;
    assert_eq!(r, Err(CallError::Protocol));
}
#[tokio::test]
async fn ambiguous_nested_fields_are_not_a_structured_success() {
    let body = r#"{"items":[{"result":false,"result":true}]}"#;
    let r = complete_structured(
        &model(),
        Context::user("test"),
        json!({"type":"object"}),
        CallOptions::with_adapter(SendJson { body, tool: false }),
    )
    .await;
    assert_eq!(r.err(), Some(CallError::InvalidOutput));
}

#[tokio::test]
async fn ordinary_text_is_not_interpreted_as_json() {
    let body = r#"{"result":false,"result":true}"#;
    let r = complete(
        &model(),
        Context::user("test"),
        CallOptions::with_adapter(SendJson { body, tool: false }),
    )
    .await
    .unwrap();
    assert_eq!(r.text, body);
}

async fn structured(body: &'static str) -> Result<Value, CallError> {
    complete_structured(
        &model(),
        Context::user("test"),
        json!({"type":"object"}),
        CallOptions::with_adapter(SendJson { body, tool: false }),
    )
    .await
    .map(|answer| answer.value)
}

#[tokio::test]
async fn names_are_local_and_only_one_document_is_accepted() {
    assert_eq!(structured(" {} {}").await, Err(CallError::InvalidOutput));
    assert_eq!(
        structured(r#" {"a":[{"X":1,"x":2},{"x":[true,null,-1,1.25]}]} "#).await,
        Ok(json!({"a":[{"X":1,"x":2},{"x":[true,null,-1,1.25]}]}))
    );
}

struct Batch(Stop);
#[async_trait::async_trait]
impl Adapter for Batch {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for (index, fragment) in [(0, r#"{"path":"a"}"#), (1, r#"{"path":"b","path":"c"}"#)] {
            out.emit(Part::ToolStart {
                index,
                id: format!("t{index}"),
                name: "read".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: fragment.into(),
            })
            .await?;
        }
        out.emit(Part::End(self.0)).await
    }
}
#[tokio::test]
async fn no_partial_batch_even_on_length_stop() {
    let invoke = async |stop| {
        stream(&model(), tools(), CallOptions::with_adapter(Batch(stop)))
            .await
            .unwrap()
            .finish()
            .await
    };
    assert_eq!(invoke(Stop::ToolUse).await, Err(CallError::Protocol));
    let short = invoke(Stop::Length).await.unwrap();
    assert_eq!(short.stop, Stop::Length);
    assert!(short.calls.is_empty());
}

#[tokio::test]
async fn downstream_numeric_features_must_not_change_object_identity() {
    let result = structured(r#"{"amount":1.25,"literal":{"$serde_json::private::Number":"1.25"}}"#)
        .await
        .unwrap();
    assert_eq!(result["amount"].as_f64(), Some(1.25));
    assert!(result["literal"].is_object());
    assert_eq!(result["literal"]["$serde_json::private::Number"], "1.25");
}

struct WideTools(usize);
#[async_trait::async_trait]
impl Adapter for WideTools {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for (index, count) in [(0, 32768), (1, self.0)] {
            out.emit(Part::ToolStart {
                index,
                id: format!("t{index}"),
                name: "read".into(),
            })
            .await?;
            // Root object, path, array, then count - 3 numbers.
            let fragment = format!(r#"{{"path":"a","data":[{}0]}}"#, "0,".repeat(count - 4));
            out.emit(Part::Arguments { index, fragment }).await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

#[tokio::test]
async fn two_valid_objects_share_one_value_limit() {
    let invoke =
        async |n| complete(&model(), tools(), CallOptions::with_adapter(WideTools(n))).await;
    assert_eq!(invoke(32768).await.unwrap().calls.len(), 2);
    assert_eq!(invoke(32769).await, Err(CallError::Limit));
}

struct Report(String);
#[async_trait::async_trait]
impl Adapter for Report {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text(self.0.clone())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn missing_and_excess_values_have_distinct_errors() {
    let prefix = format!(r#"{{"items":[{}"#, "0,".repeat(65534));
    for (suffix, err) in [("]}", CallError::InvalidOutput), ("0]}", CallError::Limit)] {
        let answer = complete_structured(
            &model(),
            Context::user("test"),
            json!({"type":"object"}),
            CallOptions::with_adapter(Report(format!("{prefix}{suffix}"))),
        )
        .await;
        assert_eq!(answer.err(), Some(err));
    }
}
