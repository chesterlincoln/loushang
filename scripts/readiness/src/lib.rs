//! 独立 SDK 消费者。只使用本地准备，绝不发送或执行工具。
use loushang::ai::{
    Adapter, Authentication, CallError, Catalog, Context, Generation, HttpAdapter, Model,
    Reasoning, Request, Tool,
};
use serde_json::json;

fn check(adapter: &HttpAdapter, request: Request<'_>) -> Result<char, CallError> {
    let local = request.preflight();
    let http = adapter.prepare(request).map(drop);
    classify(local, http)
}

fn classify(local: Result<(), CallError>, http: Result<(), CallError>) -> Result<char, CallError> {
    use CallError::Unsupported;
    match (local, http) {
        (Ok(()), Ok(())) => Ok('+'),
        (Ok(()), Err(Unsupported)) => Ok('H'),
        (Err(Unsupported), Err(Unsupported)) => Ok('D'),
        (Err(Unsupported), Ok(())) => Err(CallError::Protocol),
        (Err(Unsupported), Err(e)) | (Ok(()), Err(e)) | (Err(e), _) => Err(e),
    }
}

fn inputs() -> (Context, Context, serde_json::Value) {
    let plain = Context::user("检查报告");
    let mut tools = plain.clone();
    let schema = json!({"type":"object","properties":{"ok":{"type":"boolean"}},
                        "required":["ok"],"additionalProperties":false});
    tools.tools.push(Tool {
        name: "review".into(),
        description: "核对结果".into(),
        parameters: schema.clone(),
    });
    (plain, tools, schema)
}

/// 依次检查文本、流、工具、工具流、结构化。+ 为可准备，D 为两处拒绝，H 为仅 HTTP 拒绝。
pub fn probe(
    model: &Model,
    adapter: &HttpAdapter,
    reasoning: Reasoning,
) -> Result<String, CallError> {
    let generation = Generation {
        reasoning,
        ..Generation::default()
    };
    let (plain, tools, schema) = inputs();
    [
        (&plain, false, None),
        (&plain, true, None),
        (&tools, false, None),
        (&tools, true, None),
        (&plain, false, Some(&schema)),
    ]
    .into_iter()
    .map(|(context, streaming, schema)| {
        check(
            adapter,
            Request {
                model,
                context,
                generation: &generation,
                streaming,
                schema,
            },
        )
    })
    .collect()
}

fn row(model: &Model) -> Result<String, CallError> {
    let (kind, adapter) = match model.authentication() {
        Authentication::ApiKey { .. } => ("key", HttpAdapter::api_key(model, "offline")),
        Authentication::OAuthBearer => ("oauth", HttpAdapter::bearer(model, "offline")),
        _ => return Err(CallError::Authentication),
    };
    let adapter = adapter?;
    let mut line = format!("{} {} {kind}", model.id(), model.protocol());
    let choices = [
        ("default".into(), Reasoning::Default),
        ("on".into(), Reasoning::Enabled),
        ("off".into(), Reasoning::Disabled),
    ];
    let efforts = model
        .capabilities()
        .reasoning_efforts
        .iter()
        .map(|name| (format!("level:{name}"), Reasoning::Effort(name.clone())));
    for (name, choice) in choices.into_iter().chain(efforts) {
        let result = probe(model, &adapter, choice)?;
        line.push_str(&format!(" {name}={result}"));
    }
    Ok(line)
}

/// 一次生成整个内置目录。失败时不提供部分结果。
pub fn report() -> Result<String, Box<dyn std::error::Error>> {
    let mut result = String::new();
    for model in Catalog::builtin()?.models() {
        let line = row(model).map_err(|e| format!("{} {e}", model.id()))?;
        result.push_str(&line);
        result.push('\n');
    }
    Ok(result)
}

#[test]
fn tool_and_structured_requests_use_the_same_closed_object() {
    let (plain, tools, schema) = inputs();
    assert!(plain.tools.is_empty());
    assert_eq!(tools.tools.len(), 1);
    assert_eq!(tools.tools[0].parameters, schema);
    assert_eq!(schema["required"], json!(["ok"]));
    assert_eq!(schema["properties"]["ok"]["type"], "boolean");
    assert_eq!(schema["additionalProperties"], false);
}

#[test]
fn inconsistent_or_failed_preparation_stops_the_report() {
    use CallError::{Authentication, Protocol, Unsupported};
    assert_eq!(classify(Err(Unsupported), Ok(())), Err(Protocol));
    assert_eq!(
        classify(Err(Unsupported), Err(Authentication)),
        Err(Authentication)
    );
    assert_eq!(classify(Err(Protocol), Err(Unsupported)), Err(Protocol));
    assert_eq!(classify(Ok(()), Err(Authentication)), Err(Authentication));
}
