#[path = "../prototypes/r05/fixture.rs"]
mod fixture;
use fixture::*;
use loushang::ai::*;
use serde_json::json;
use std::sync::{Arc, OnceLock};

const MESSAGES: &str = "anthropic-messages";
const PROTOCOLS: [&str; 3] = ["openai-completions", "openai-responses", MESSAGES];
const REPORT: &str = r#"{"passed":false}"#;

#[tokio::test]
async fn compare_text_and_report_for_the_same_binding() {
    for protocol in PROTOCOLS {
        let model = binding(protocol, true).unwrap();
        for structured in [false, true] {
            let body = Arc::new(OnceLock::new());
            let mut options = CallOptions::with_adapter(Local {
                body: body.clone(),
                text: REPORT,
                stop: Stop::Complete,
            });
            if protocol == MESSAGES {
                options.generation.reasoning = Reasoning::Effort("high".into());
            }
            let prompt = Context::user("verify");
            let reply = if structured {
                let report = complete_structured(&model, prompt, schema(), options)
                    .await
                    .unwrap();
                assert_eq!(report.value, json!({"passed":false}));
                report.reply
            } else {
                complete(&model, prompt, options).await.unwrap()
            };
            assert_eq!(reply.origin(), (model.id(), model.protocol()));
            assert_eq!(reply.text, REPORT);
            assert_eq!(reply.stop, Stop::Complete);
            let body = body.get().unwrap();
            check_format(model.protocol(), body, structured);
        }
    }
}

#[tokio::test]
async fn truncated_or_untrustworthy_is_not_a_verdict() {
    for protocol in PROTOCOLS {
        let model = binding(protocol, true).unwrap();
        for (text, stop, expected) in [
            (REPORT, Stop::Length, CallError::Truncated),
            (
                r#"{"passed":"false"}"#,
                Stop::Complete,
                CallError::InvalidOutput,
            ),
            (
                r#"{"passed":false,"passed":true}"#,
                Stop::Complete,
                CallError::InvalidOutput,
            ),
        ] {
            let opts = CallOptions::with_adapter(Local {
                body: Arc::default(),
                text,
                stop,
            });
            let result = complete_structured(&model, Context::user("verify"), schema(), opts).await;
            assert_eq!(result.err(), Some(expected));
        }
    }
}

#[tokio::test]
async fn a_disabled_binding_never_delivers() {
    let model = binding(MESSAGES, false).unwrap();
    let body = Arc::new(OnceLock::new());
    let opts = CallOptions::with_adapter(Local {
        body: body.clone(),
        text: REPORT,
        stop: Stop::Complete,
    });
    let result = complete_structured(&model, Context::user("verify"), schema(), opts).await;
    assert_eq!(result.err(), Some(CallError::Unsupported));
    assert!(body.get().is_none());
}

fn check_format(protocol: Protocol, body: &serde_json::Value, structured: bool) {
    let format = match protocol {
        Protocol::OpenAiCompletions => &body["response_format"]["json_schema"],
        Protocol::OpenAiResponses => &body["text"]["format"],
        Protocol::AnthropicMessages => {
            assert_eq!(body["output_config"]["effort"], "high");
            assert!(body.get("output_format").is_none());
            if structured {
                assert_eq!(
                    body["output_config"]["format"],
                    json!({"type":"json_schema","schema":schema()})
                );
            }
            &body["output_config"]["format"]
        }
        _ => panic!("unexpected protocol"),
    };
    if structured {
        assert_eq!(format["schema"], schema());
    } else {
        assert!(format.is_null());
    }
}
