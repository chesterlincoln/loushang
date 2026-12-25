use loushang::ai::*;
use serde_json::Value;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Capture(Mutex<Vec<Value>>);
#[async_trait::async_trait]
impl Recorder for Capture {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        self.0.lock().unwrap().push(request.body.clone());
        Err(CallError::Recording)
    }
}

#[tokio::test]
async fn all_catalog_routes_can_prepare_without_exposing_auth() {
    let catalog = Catalog::builtin().unwrap();
    let mut count = 0;
    for model in catalog.models() {
        let dummy = "test-only-key";
        let transport = match model.authentication() {
            Authentication::OAuthBearer => HttpAdapter::bearer(model, dummy),
            Authentication::ApiKey { .. } => HttpAdapter::api_key(model, dummy),
            _ => panic!("missing built-in authentication"),
        }
        .unwrap();
        let capture = Arc::new(Capture::default());
        let mut options = CallOptions::with_adapter(transport);
        options.recorder = Some(capture.clone());
        assert_eq!(
            complete(model, Context::user("ping"), options).await,
            Err(CallError::Recording),
            "{}",
            model.id()
        );
        let recorded = capture.0.lock().unwrap();
        assert_eq!(recorded.len(), 1);
        let payload = &recorded[0];
        assert!(!payload.to_string().contains(dummy));
        assert!(payload["headers"].is_object());
        assert_eq!(payload["body"]["model"], model.upstream_id());
        let messages = if model.protocol() == Protocol::OpenAiResponses {
            "input"
        } else {
            "messages"
        };
        assert!(payload["body"][messages].to_string().contains("ping"));
        count += 1;
    }
    assert_eq!(count, 44);
}

#[test]
fn reject_invalid_credentials_and_wrong_auth_method() {
    let c = Catalog::builtin().unwrap();
    let m = c.resolve("deepseek:deepseek-v4-pro").unwrap();
    for invalid in ["", " ", "bad\r\nheader", "a\0b"] {
        assert!(matches!(
            HttpAdapter::api_key(m, invalid),
            Err(CallError::Authentication)
        ));
    }
    assert!(matches!(
        HttpAdapter::bearer(m, "test"),
        Err(CallError::Authentication)
    ));
    let oauth = c
        .models()
        .find(|m| matches!(m.authentication(), Authentication::OAuthBearer))
        .unwrap();
    assert!(matches!(
        HttpAdapter::api_key(oauth, "test"),
        Err(CallError::Authentication)
    ));
}

#[tokio::test]
async fn same_identity_cannot_redirect_a_bound_key() {
    let text = include_str!("../data/lab.json");
    let a = Catalog::from_json(text).unwrap();
    let b = Catalog::from_json(&text.replace("inference.", "other.")).unwrap();
    let adapter = HttpAdapter::api_key(a.resolve("lab:west:writer").unwrap(), "dummy").unwrap();
    let mut opts = CallOptions::with_adapter(adapter);
    let capture = Arc::new(Capture::default());
    opts.recorder = Some(capture.clone());
    assert_eq!(
        complete(
            b.resolve("lab:west:writer").unwrap(),
            Context::user("hi"),
            opts
        )
        .await,
        Err(CallError::Authentication)
    );
    assert!(capture.0.lock().unwrap().is_empty());
}

#[test]
fn protocol_tools_headers_and_output_modes_for_every_route() {
    use serde_json::json;
    let catalog = Catalog::builtin().unwrap();
    let mut ctx = Context::user("ping");
    ctx.system = Some("system prompt".into());
    let schema = json!({"type":"object","properties":{"value":{"type":"string"}},"required":["value"],"additionalProperties":false});
    ctx.tools.push(Tool {
        name: "lookup".into(),
        description: "find".into(),
        parameters: schema.clone(),
    });
    let mut totals = [0; 3];
    for m in catalog.models() {
        let a = match m.authentication() {
            Authentication::OAuthBearer => HttpAdapter::bearer(m, "test-token"),
            _ => HttpAdapter::api_key(m, "test-token"),
        }
        .unwrap();
        let prepare = |schema, temperature| {
            a.prepare(Request {
                model: m,
                context: &ctx,
                streaming: true,
                generation: &Generation {
                    temperature,
                    ..Default::default()
                },
                schema,
            })
        };
        let p = prepare(None, None).unwrap();
        let body = &p["body"];
        let h = &p["headers"];
        let tool = &body["tools"][0];
        assert_eq!(body["stream"], true);
        assert!(body.to_string().contains("system prompt"));
        assert!(!p.to_string().contains("test-token"));
        for key in h.as_object().unwrap().keys() {
            assert!(matches!(
                key.as_str(),
                "anthropic-version" | "originator" | "OpenAI-Beta" | "anthropic-beta"
            ));
        }
        if m.capabilities().temperature {
            assert_eq!(
                prepare(None, Some(0.3)).unwrap()["body"]["temperature"],
                0.3
            );
        } else {
            assert_eq!(prepare(None, Some(0.3)), Err(CallError::Unsupported));
        }
        let structured = prepare(Some(&schema), None);
        match m.protocol() {
            Protocol::OpenAiCompletions => {
                totals[0] += 1;
                assert_eq!(tool["function"]["parameters"], schema);
                assert!(h.as_object().unwrap().is_empty());
                assert!(structured.unwrap()["body"]["response_format"].is_object());
            }
            Protocol::OpenAiResponses => {
                totals[1] += 1;
                assert_eq!(tool["parameters"], schema);
                assert_eq!(tool["name"], "lookup");
                if m.id().endpoint() == "coding-responses" {
                    assert_eq!(h["originator"], "loushang");
                    assert_eq!(h["OpenAI-Beta"], "responses=experimental");
                }
                assert_eq!(
                    structured.unwrap()["body"]["text"]["format"]["schema"],
                    schema
                );
            }
            Protocol::AnthropicMessages => {
                totals[2] += 1;
                assert_eq!(tool["input_schema"], schema);
                assert_eq!(body["messages"][0]["content"][0]["text"], "ping");
                assert_eq!(h["anthropic-version"], "2023-06-01");
                assert_eq!(structured, Err(CallError::Unsupported));
            }
            _ => unreachable!(),
        }
    }
    assert_eq!(totals, [18, 16, 10]);
}
