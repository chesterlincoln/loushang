//! 独立验证工程的受控装配，仅供同目录的测试和示例使用。
use loushang::ai::*;
use serde_json::json;
use std::time::Duration;

pub const PROTOCOLS: [Protocol; 3] = [
    Protocol::OpenAiCompletions,
    Protocol::OpenAiResponses,
    Protocol::AnthropicMessages,
];

fn local_address(case: &str) -> Result<String, Box<dyn std::error::Error>> {
    let port = std::env::var("LAB_PORT")?.parse::<u16>()?;
    let prefix = match std::env::var("LAB_PREFIX")?.as_str() {
        "one" => "one",
        "two" => "two",
        _ => return Err("未知试验路径".into()),
    };
    Ok(format!("https://127.0.0.1:{port}/{prefix}/{case}"))
}

pub fn fixture(
    api: Protocol,
    case: &str,
) -> Result<(Model, Context, CallOptions), Box<dyn std::error::Error>> {
    fixture_with_pricing(api, case, None)
}

pub fn fixture_with_pricing(
    api: Protocol,
    case: &str,
    pricing: Option<serde_json::Value>,
) -> Result<(Model, Context, CallOptions), Box<dyn std::error::Error>> {
    let address = local_address(case)?;
    let mut binding = json!({"bindings":[{
        "id":"lab:west:writer","protocol":api.to_string(),"displayName":"Writer",
        "baseUrl":address,
        "capabilities":{"contextWindow":8192,"input":["text"],"output":["text"],
            "stream":true,"toolUse":true,"reasoning":false,"structuredOutput":false,
            "attachment":false,"temperature":true}
    }]});
    if let Some(rates) = pricing {
        binding["bindings"][0]["pricing"] = rates;
    }
    let catalog = Catalog::from_json(&binding.to_string())?;
    let model = catalog.resolve("lab/writer")?.clone();
    let mut ctx = Context::user("核对项目");
    ctx.tools.push(Tool{
        name:"read".into(),description:"查看文件".into(),
        parameters:json!({"type":"object","properties":{"file":{"type":"string"}},"required":["file"]}),
    });
    let mut opts = CallOptions::with_adapter(HttpAdapter::api_key(&model, "lab-only")?);
    opts.timeout = Duration::from_secs(6);
    opts.idle_timeout = Duration::from_secs(4);
    opts.max_attempts = 2;
    Ok((model, ctx, opts))
}

/// 只接收刚刚确认、未经修改的 SDK 结果。上层仍需核对权限。
pub fn for_review(result: &Result<Reply, CallError>) -> &[ToolCall] {
    match result {
        Ok(reply) if reply.stop == Stop::ToolUse => &reply.calls,
        _ => &[],
    }
}
