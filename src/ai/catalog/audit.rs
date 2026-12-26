//! Check the frozen fixture independently of the typed loading path.
use super::*;
use serde_json::{Value, json};

fn optional<T: serde::de::DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).unwrap()
}

#[test]
fn each_binding_projects_effective_capabilities_defaults_rates_and_transport() {
    let source: Value = serde_json::from_str(include_str!("../../../data/models.json")).unwrap();
    for model in Catalog::builtin().unwrap().models() {
        let p = &source["providers"][model.id.provider()];
        let e = &p["endpoints"][model.id.endpoint()];
        let m = &e["models"][model.id.model()];
        let c = &model.capabilities;
        let mut capabilities = json!({
            "stream":c.stream,"toolUse":c.tool_use,"reasoning":c.reasoning,
            "contextWindow":c.context_window,"maxTokens":c.max_tokens,
            "temperature":c.temperature,"attachment":c.attachment,
            "reasoningRequired":c.reasoning_required,"structuredOutput":c.structured_output,
            "reasoningEfforts":c.reasoning_efforts,
            "providerCompaction":c.provider_compaction.map(|v|v.to_string())
        });
        for (field, list) in [("input", &c.input), ("output", &c.output)] {
            capabilities[field] = json!(
                list.iter()
                    .map(|m| match m {
                        Modality::Text => "text",
                        Modality::Image => "image",
                    })
                    .collect::<Vec<_>>()
            );
        }
        let mut expected = m["capabilities"].clone();
        for (key, default) in [
            ("maxTokens", Value::Null),
            ("reasoningRequired", json!(false)),
            ("reasoningEfforts", json!([])),
            ("providerCompaction", Value::Null),
        ] {
            expected
                .as_object_mut()
                .unwrap()
                .entry(key)
                .or_insert(default);
        }
        assert_eq!(capabilities, expected, "{}", model.id);
        let layers = [&m["defaults"], &e["defaults"]];
        let expected = |key: &str| layers.iter().find_map(|layer| layer.get(key));
        assert_eq!(
            model.defaults.max_output_tokens,
            layers
                .iter()
                .find_map(|d| d["maxOutputTokens"].as_u64().or(d["maxTokens"].as_u64()))
        );
        assert_eq!(
            model.defaults.reasoning_effort.as_deref(),
            expected("reasoningEffort").and_then(Value::as_str)
        );
        assert_eq!(
            model.defaults.temperature,
            expected("temperature").and_then(Value::as_f64)
        );
        assert_eq!(
            model.defaults.context_window,
            expected("contextWindow").and_then(Value::as_u64)
        );
        let price = &m["pricing"];
        assert_eq!(model.pricing.is_some(), !price.is_null());
        if let Some(rate) = model.pricing() {
            assert_eq!(rate.currency, price["currency"]);
            assert_eq!(Some(rate.input), price["input"].as_f64());
            assert_eq!(Some(rate.output), price["output"].as_f64());
            assert_eq!(rate.cache_read, price["cacheRead"].as_f64());
            assert_eq!(rate.cache_write, price["cacheWrite"].as_f64());
        }
        let auth = m
            .get("auth")
            .or_else(|| e.get("auth"))
            .or_else(|| p.get("auth"));
        let auth = auth.unwrap_or(&Value::Null);
        match model.authentication() {
            Authentication::ApiKey {
                header,
                prefix,
                variables,
            } => {
                let vars = auth
                    .get("apiKeyEnvs")
                    .cloned()
                    .unwrap_or_else(|| json!([auth["apiKeyEnv"]]));
                assert_eq!(auth["kind"], "apiKey");
                assert_eq!(json!(variables), vars);
                assert_eq!(auth["header"], *header);
                assert_eq!(auth["prefix"], *prefix);
            }
            Authentication::OAuthBearer => assert_eq!(
                *auth,
                json!({"kind":"oauth","header":"Authorization","prefix":"Bearer "})
            ),
            Authentication::Explicit => assert!(auth.is_null()),
        }
        let t = model.transport.as_ref().unwrap();
        assert_eq!(t.headers, optional(&e["headers"]).unwrap_or_default());
        assert_eq!(t.base_url_env, optional(&e["baseUrlEnv"]));
        let mut merged = e["adapter"].clone();
        if let Some(values) = m["adapter"].as_object() {
            for (key, v) in values {
                merged[key] = v.clone();
            }
        }
        assert_eq!(json!(t.adapter), merged);
    }
}

#[test]
fn hints_are_protocol_specific_and_typed() {
    let valid = Catalog::builtin().unwrap();
    let mut hints = valid
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .transport
        .clone()
        .unwrap();
    for (key, value) in [
        ("developerRole", json!(1)),
        ("strictSchema", json!(null)),
        ("reasoningFormat", json!("unknown")),
        ("thinkingMode", json!("adaptive")),
        ("extra", json!(true)),
    ] {
        let mut bad = hints.clone();
        bad.adapter.insert(key.into(), value);
        assert_eq!(
            bad.validate(Protocol::OpenAiCompletions),
            Err(CatalogError::InvalidCatalog)
        );
    }
    hints
        .headers
        .insert("Authorization".into(), "hidden".into());
    assert!(hints.validate(Protocol::OpenAiCompletions).is_err());
}

#[test]
fn old_http_credentials_reject_changed_auth_or_transport_metadata() {
    use crate::ai::{Adapter, CallError, Context, Generation, HttpAdapter, Request};
    let catalog = Catalog::builtin().unwrap();
    let original = catalog.resolve("deepseek:deepseek-v4-pro").unwrap();
    let adapter = HttpAdapter::api_key(original, "test-only").unwrap();
    let mut auth = original.clone();
    auth.auth = Authentication::Explicit;
    let mut header = original.clone();
    header
        .transport
        .as_mut()
        .unwrap()
        .headers
        .insert("X-Client".into(), "new".into());
    let mut hint = original.clone();
    hint.transport.as_mut().unwrap().adapter.clear();
    assert_ne!(hint, *original);
    for changed in [auth, header, hint] {
        assert_eq!(
            adapter.prepare(Request {
                model: &changed,
                context: &Context::user("hello"),
                generation: &Generation::default(),
                streaming: false,
                schema: None,
            }),
            Err(CallError::Authentication)
        );
    }
}
