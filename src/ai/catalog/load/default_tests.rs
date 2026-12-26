//! Verify the trusted tree with several non-default identities and sibling models.
use super::trusted;
use serde_json::{Value, json};

pub(super) fn fixture() -> Value {
    let declaration: Value =
        serde_json::from_str(include_str!("../../../../data/route.json")).unwrap();
    let caps = &declaration["bindings"][0]["capabilities"];
    json!({"providers":{"fictional":{"endpoints":{"west":{
        "api":"openai-completions","baseUrl":"https://example.org","adapter":{},
        "defaults":{"maxTokens":900,"temperature":1.1,"contextWindow":3072},
        "models":{
          "first":{"upstreamId":"other/first","displayName":"One","capabilities":caps,
                   "defaults":{"maxOutputTokens":400,"temperature":0.0}},
          "second":{"displayName":"Two","capabilities":caps}
        }
    }}}}})
}

#[test]
fn endpoint_and_model_defaults_are_merged_field_by_field() {
    let catalog = trusted(&fixture().to_string()).unwrap();
    let first = catalog.resolve("fictional/first").unwrap();
    let second = catalog.resolve("fictional/second").unwrap();
    assert_eq!(first.upstream_id(), "other/first");
    assert_eq!(first.defaults().max_output_tokens, Some(400));
    assert_eq!(first.defaults().temperature, Some(0.));
    assert_eq!(first.defaults().context_window, Some(3072));
    assert_eq!(second.upstream_id(), "second");
    assert_eq!(second.defaults().max_output_tokens, Some(900));
    assert_eq!(second.defaults().temperature, Some(1.1));
    assert_eq!(second.defaults().context_window, Some(3072));
}

#[test]
fn invalid_declarations_fail_even_when_replaced() {
    for bad in [
        json!({"maxTokens":0}),
        json!({"maxTokens":10,"maxOutputTokens":10}),
        json!({"temperature":-0.1}),
        json!({"temperature":null}),
        json!({"contextWindow":0}),
        json!({"reasoningEffort":" "}),
        json!({"unrecognized":true}),
        Value::Null,
    ] {
        let mut f = fixture();
        let e = &mut f["providers"]["fictional"]["endpoints"]["west"];
        e["models"].as_object_mut().unwrap().remove("second");
        e["defaults"] = bad;
        assert!(trusted(&f.to_string()).is_err());
    }
}

#[test]
fn incompatible_defaults_are_rejected_on_the_effective_model() {
    for bad in [
        json!({"contextWindow":300}),
        json!({"contextWindow":8193}),
        json!({"maxOutputTokens":2049}),
        json!({"reasoningEffort":"high"}),
    ] {
        let mut f = fixture();
        let e = &mut f["providers"]["fictional"]["endpoints"]["west"];
        e["models"]["second"]["defaults"] = bad;
        assert!(trusted(&f.to_string()).is_err());
    }
    for id in [Value::Null, json!("\n"), json!(" \t"), json!(123)] {
        let mut f = fixture();
        f["providers"]["fictional"]["endpoints"]["west"]["models"]["second"]["upstreamId"] = id;
        assert!(trusted(&f.to_string()).is_err());
    }
}

#[test]
fn model_cannot_hide_duplicate_or_null_fields() {
    let text = fixture().to_string();
    for invalid in [
        text.replace(
            "\"maxOutputTokens\":400",
            "\"maxTokens\":500,\"maxOutputTokens\":400",
        ),
        text.replace("\"maxTokens\":900", "\"maxTokens\":900,\"maxTokens\":900"),
        text.replace(
            "\"upstreamId\":",
            "\"upstreamId\":\"DO_NOT_ECHO\",\"upstreamId\":",
        ),
        text.replace("\"temperature\":0.0", "\"temperature\":null"),
        text.replace("\"temperature\":0.0", "\"other\":\"DO_NOT_ECHO\""),
    ] {
        assert_ne!(invalid, text);
        let error = trusted(&invalid).unwrap_err();
        assert!(matches!(error, super::CatalogError::InvalidData { .. }));
        assert!(!format!("{error} {error:?}").contains("DO_NOT_ECHO"));
    }
}
#[test]
fn adaptive_support_does_not_turn_on_reasoning_by_default() {
    use crate::ai::{Adapter, Context, Generation, HttpAdapter, Reasoning, Request};
    let mut data = fixture();
    let endpoint = &mut data["providers"]["fictional"]["endpoints"]["west"];
    endpoint["api"] = json!("anthropic-messages");
    endpoint["adapter"] = json!({"thinkingMode":"adaptive"});
    let caps = &mut endpoint["models"]["second"]["capabilities"];
    caps["reasoning"] = true.into();
    caps["reasoningEfforts"] = json!(["high"]);
    let catalog = trusted(&data.to_string()).unwrap();
    let model = catalog.resolve("fictional/second").unwrap();
    let a = HttpAdapter::api_key(model, "test-only").unwrap();
    let preview = |reasoning| {
        a.prepare(Request {
            model,
            context: &Context::user("hello"),
            generation: &Generation {
                reasoning,
                ..Generation::default()
            },
            streaming: false,
            schema: None,
        })
        .unwrap()["body"]
            .clone()
    };
    let ordinary = preview(Reasoning::Default);
    assert!(ordinary.get("thinking").is_none());
    assert!(ordinary.get("output_config").is_none());
    assert_eq!(
        preview(Reasoning::Effort("high".into()))["thinking"]["type"],
        "adaptive"
    );
    // Adaptive thinking by itself does not promise an off switch.
    let g = Generation {
        reasoning: Reasoning::Disabled,
        ..Default::default()
    };
    let request = |model: &crate::ai::Model| {
        HttpAdapter::api_key(model, "offline")
            .unwrap()
            .prepare(Request {
                model,
                context: &Context::user("hello"),
                generation: &g,
                streaming: false,
                schema: None,
            })
    };
    assert_eq!(
        request(model).err(),
        Some(crate::ai::CallError::Unsupported)
    );
    data["providers"]["fictional"]["endpoints"]["west"]["models"]["second"]["capabilities"]["reasoningRequired"] =
        json!(false);
    let optional = trusted(&data.to_string()).unwrap();
    let body = request(optional.resolve("fictional/second").unwrap()).unwrap();
    assert_eq!(body["body"]["thinking"]["type"], "disabled");
}

#[test]
fn trusted_loading_preserves_declared_controls_on_each_sibling() {
    let mut data = fixture();
    let models = &mut data["providers"]["fictional"]["endpoints"]["west"]["models"];
    for name in ["first", "second"] {
        models[name]["capabilities"]["reasoning"] = json!(true);
    }
    models["first"]["capabilities"]["reasoningRequired"] = json!(false);
    models["first"]["capabilities"]["reasoningEfforts"] = json!([]);
    let catalog = trusted(&data.to_string()).unwrap();
    let a = catalog.resolve("fictional/first").unwrap().capabilities();
    let b = catalog.resolve("fictional/second").unwrap().capabilities();
    assert_eq!(a.reasoning_requirement(), Some(false));
    assert_eq!(a.declared_efforts(), Some([].as_slice()));
    assert_eq!(b.reasoning_requirement(), None);
    assert_eq!(b.declared_efforts(), None);
    assert_eq!(a.reasoning_required, b.reasoning_required);
    assert_eq!(a.reasoning_efforts, b.reasoning_efforts);
    assert_ne!(a, b);
}
