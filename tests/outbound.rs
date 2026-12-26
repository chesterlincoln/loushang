use loushang::ai::*;
use serde_json::{Value, json};
fn preview(m: &Model, streaming: bool, tools: bool) -> Result<Value, CallError> {
    let mut ctx = Context::user("read");
    if tools {
        ctx.tools.push(Tool {
            name: "read".into(),
            description: "read".into(),
            parameters: json!({"type":"object"}),
        });
    }
    HttpAdapter::api_key(m, "local-demo")?.prepare(Request {
        model: m,
        streaming,
        context: &ctx,
        generation: &Generation::default(),
        schema: None,
    })
}

#[test]
fn only_declared_streaming_tool_routes_request_granular_updates() {
    let c = Catalog::builtin().unwrap();
    let mut total = 0;
    for m in c
        .models()
        .filter(|m| m.protocol() == Protocol::AnthropicMessages)
    {
        for stream in [true, false] {
            for tools in [true, false] {
                let request = preview(m, stream, tools).unwrap();
                let beta = &request["headers"]["anthropic-beta"];
                if stream && tools && m.id().to_string().starts_with("anthropic:") {
                    assert_eq!(beta, "fine-grained-tool-streaming-2025-05-14");
                    total += 1;
                } else {
                    assert!(beta.is_null());
                }
            }
        }
    }
    assert_eq!(total, 4);
}

#[test]
fn disabled_tools_never_request_fine_grained_updates() {
    let catalog = Catalog::builtin().unwrap();
    for model in catalog
        .models()
        .filter(|m| m.id().provider() == "anthropic")
    {
        let mut ctx = Context::user("hello");
        ctx.tools.push(Tool {
            name: "read".into(),
            description: "read".into(),
            parameters: json!({"type":"object"}),
        });
        for choice in [
            ToolChoice::None,
            ToolChoice::Required,
            ToolChoice::Named("read".into()),
        ] {
            let disabled = matches!(choice, ToolChoice::None);
            let p = HttpAdapter::api_key(model, "local-demo")
                .unwrap()
                .prepare(Request {
                    model,
                    context: &ctx,
                    streaming: true,
                    generation: &Generation {
                        tool_choice: choice,
                        ..Default::default()
                    },
                    schema: None,
                })
                .unwrap();
            assert_eq!(p["headers"]["anthropic-beta"].is_null(), disabled);
            assert_eq!(p["body"]["tool_choice"]["type"] == "none", disabled);
        }
    }
}
