use loushang::ai::{CallError, Catalog, HttpAdapter, Reasoning};
use readiness::{probe, report};
use serde_json::json;

fn sample(stream: bool, tools: bool, structured: bool) -> Catalog {
    let document = json!({"bindings":[{
        "id":"lab:west:writer",
        "baseUrl":"https://example.invalid/v1",
        "protocol":"openai-completions",
        "displayName":"Writer",
        "capabilities":{
            "contextWindow":8192, "input":["text"], "output":["text"],
            "stream":stream, "toolUse":tools, "reasoning":false,
            "structuredOutput":structured, "attachment":false, "temperature":true
        }
    }]});
    Catalog::from_json(&document.to_string()).unwrap()
}

#[test]
fn one_option_does_not_stand_for_another() {
    for (stream, tools, structured, expected) in [
        (true, true, false, "++++D"),
        (true, false, false, "++DDD"),
        (false, true, false, "+D+DD"),
        (false, false, false, "+DDDD"),
        (false, false, true, "+DDD+"),
        (true, true, false, "++++D"),
    ] {
        let catalog = sample(stream, tools, structured);
        let model = catalog.resolve("lab/writer").unwrap();
        let adapter = HttpAdapter::api_key(model, "offline").unwrap();
        assert_eq!(
            probe(model, &adapter, Reasoning::Default).unwrap(),
            expected
        );
        assert_eq!(probe(model, &adapter, Reasoning::Enabled).unwrap(), "DDDDD");
    }
}

#[test]
fn an_old_adapter_is_an_error_even_if_preflight_would_refuse() {
    let old = sample(true, true, false);
    let new = sample(true, false, false);
    let adapter = HttpAdapter::api_key(old.resolve("lab/writer").unwrap(), "offline").unwrap();
    for choice in [Reasoning::Default, Reasoning::Enabled] {
        assert_eq!(
            probe(new.resolve("lab/writer").unwrap(), &adapter, choice),
            Err(CallError::Authentication)
        );
    }
}

#[test]
fn identical_short_name_has_different_http_limits() {
    let output = report().unwrap();
    assert!(output.contains("kimi-code:kimi-code-openai:kimi-for-coding openai-completions key default=+++++ on=+++++ off=HHHHH "));
    assert!(output.contains("kimi-code:kimi-code-anthropic:kimi-for-coding anthropic-messages key default=++++D on=++++D off=++++D "));
    assert!(output.contains("dashscope:openai-responses:qwen3.7-plus openai-responses key default=+++++ on=HHHHH off=HHHHH\n"));
    assert_eq!(output, include_str!("matrix.txt"));
    assert_eq!(output, report().unwrap());
}
