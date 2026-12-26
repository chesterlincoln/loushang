use loushang::ai::{Adapter, CallError, Catalog, Context, Generation, HttpAdapter, Model, Request};
use serde_json::Value;
const INPUT: &str = include_str!("../data/route.json");

fn preview(
    adapter: &HttpAdapter,
    model: &Model,
    generation: &Generation,
) -> Result<Value, CallError> {
    adapter.prepare(Request {
        model,
        context: &Context::user("offline"),
        generation,
        streaming: false,
        schema: None,
    })
}

#[test]
fn configured_defaults_and_call_override_are_distinct() {
    let catalog = Catalog::from_json(INPUT).unwrap();
    let model = catalog.resolve("lab/editor").unwrap();
    let adapter = HttpAdapter::api_key(model, "offline-only").unwrap();
    let before = preview(&adapter, model, &Generation::default()).unwrap();
    assert_eq!(model.defaults().context_window, Some(4096));
    assert_eq!(model.capabilities().context_window, 8192);
    assert!(before["body"].get("contextWindow").is_none());
    assert!(before["body"].get("context_window").is_none());
    assert_eq!(before["body"]["model"], "editor-v2");
    assert_eq!(before["body"]["temperature"], 0.4);
    assert_eq!(before["body"]["max_tokens"], 512);
    let explicit = Generation {
        temperature: Some(0.),
        max_output_tokens: Some(250),
        ..Default::default()
    };
    let after = preview(&adapter, model, &explicit).unwrap();
    assert_eq!(after["body"]["temperature"], 0.);
    assert_eq!(after["body"]["max_tokens"], 250);
    assert_eq!(
        before,
        preview(&adapter, model, &Generation::default()).unwrap()
    );
}

#[test]
fn changes_to_effective_values_invalidate_an_existing_adapter() {
    let old = Catalog::from_json(INPUT).unwrap();
    let model = old.resolve("lab/editor").unwrap();
    let adapter = HttpAdapter::api_key(model, "offline-only").unwrap();
    for new in [
        INPUT.replace("editor-v2", "new-name"),
        INPUT.replace("0.4", "0.5"),
        INPUT.replace("4096", "4000"),
    ] {
        let catalog = Catalog::from_json(&new).unwrap();
        let changed = catalog.get(model.id()).unwrap();
        assert_eq!(
            preview(&adapter, changed, &Generation::default()),
            Err(CallError::Authentication)
        );
    }
    assert_eq!(model.upstream_id(), "editor-v2");
}

#[test]
fn reject_contradictory_or_malformed_explicit_values() {
    for invalid in [
        INPUT.replace("0.4", "2.1"),
        INPUT.replace("0.4", "null"),
        INPUT.replace("0.4", "true"),
        INPUT.replace("4096", "0"),
        INPUT.replace("4096", "9000"),
        INPUT.replace("4096", "500"),
        INPUT.replace("512", "2049"),
        INPUT.replace("512", "512, \"maxOutputTokens\":512"),
        INPUT.replace("512", "512, \"maxTokens\":512"),
        INPUT.replace("editor-v2", " "),
        INPUT.replace("\"editor-v2\"", "null"),
        INPUT.replace("\"temperature\": true", "\"temperature\": false"),
    ] {
        assert_ne!(invalid, INPUT);
        assert!(Catalog::from_json(&invalid).is_err(), "{invalid}");
    }
}
#[test]
fn three_protocols_apply_the_selected_route_without_confusing_model_id() {
    for (protocol, field) in [
        ("openai-completions", "max_tokens"),
        ("openai-responses", "max_output_tokens"),
        ("anthropic-messages", "max_tokens"),
    ] {
        let c = Catalog::from_json(&INPUT.replace("openai-completions", protocol)).unwrap();
        let model = c.resolve("lab/editor").unwrap();
        assert_eq!(model.id().to_string(), "lab:west:editor");
        let adapter = HttpAdapter::api_key(model, "offline-only").unwrap();
        let prepared = preview(&adapter, model, &Generation::default()).unwrap();
        let body = &prepared["body"];
        assert_eq!(body["model"], "editor-v2");
        assert_eq!(body[field], 512);
        assert_eq!(body["temperature"], 0.4);
        let explicit = Generation {
            temperature: Some(1.0),
            max_output_tokens: Some(768),
            ..Default::default()
        };
        let updated = preview(&adapter, model, &explicit).unwrap();
        assert_eq!(updated["body"][field], 768);
        assert_eq!(updated["body"]["temperature"], 1.0);
    }
}

#[test]
fn incompatible_temperature_is_present_in_the_bad_fixture() {
    let mut input: Value = serde_json::from_str(INPUT).unwrap();
    let capabilities = &mut input["bindings"][0]["capabilities"];
    assert_eq!(capabilities["temperature"], true);
    capabilities["temperature"] = false.into();
    let changed = input.to_string();
    assert_eq!(input["bindings"][0]["defaults"]["temperature"], 0.4);
    assert!(Catalog::from_json(&changed).is_err());
}

#[test]
fn reasoning_limits_and_different_defaults_are_enforced() {
    use loushang::ai::Reasoning;
    let mut input: Value = serde_json::from_str(INPUT).unwrap();
    let entry = &mut input["bindings"][0];
    let caps = &mut entry["capabilities"];
    caps["reasoning"] = true.into();
    caps["reasoningRequired"] = true.into();
    caps["reasoningEfforts"] = serde_json::json!(["none", "low", "high"]);
    entry["defaults"]["reasoningEffort"] = "low".into();
    let valid = input.to_string();
    let catalog = Catalog::from_json(&valid).unwrap();
    let model = catalog.resolve("lab/editor").unwrap();
    let adapter = HttpAdapter::api_key(model, "offline-only").unwrap();
    assert_eq!(
        preview(&adapter, model, &Generation::default()).unwrap()["body"]["reasoning_effort"],
        "low"
    );
    for value in [Reasoning::Disabled, Reasoning::Effort("none".into())] {
        assert_eq!(
            preview(
                &adapter,
                model,
                &Generation {
                    reasoning: value,
                    ..Default::default()
                }
            ),
            Err(CallError::Unsupported)
        );
    }
    for value in ["none", "unknown"] {
        input["bindings"][0]["defaults"]["reasoningEffort"] = value.into();
        assert!(Catalog::from_json(&input.to_string()).is_err());
    }
    for (field, value) in [
        ("reasoningEffort", Value::from("high")),
        ("maxOutputTokens", Value::from(900)),
    ] {
        let mut changed: Value = serde_json::from_str(&valid).unwrap();
        changed["bindings"][0]["defaults"][field] = value;
        let fresh = Catalog::from_json(&changed.to_string()).unwrap();
        assert_eq!(
            preview(
                &adapter,
                fresh.get(model.id()).unwrap(),
                &Generation::default()
            ),
            Err(CallError::Authentication)
        );
    }
}

#[test]
fn every_compiled_route_previews_and_unsupported_explicit_limits_fail() {
    use loushang::ai::Authentication;
    let c = Catalog::builtin().unwrap();
    assert_eq!(c.models().len(), 44);
    let mut unsupported = 0;
    for m in c.models() {
        let a = match m.authentication() {
            Authentication::OAuthBearer => HttpAdapter::bearer(m, "dummy-only"),
            _ => HttpAdapter::api_key(m, "dummy-only"),
        }
        .unwrap();
        let p = preview(&a, m, &Generation::default()).unwrap();
        assert_eq!(p["body"]["model"], m.upstream_id());
        assert!(!p.to_string().contains("dummy-only"));
        if m.id().endpoint() == "coding-responses" {
            assert!(m.defaults().max_output_tokens.is_some());
            assert!(p["body"].get("max_output_tokens").is_none());
            assert_eq!(
                preview(
                    &a,
                    m,
                    &Generation {
                        max_output_tokens: Some(2),
                        ..Default::default()
                    }
                ),
                Err(CallError::Unsupported)
            );
            unsupported += 1;
        }
    }
    assert_eq!(unsupported, 5);
}

#[test]
fn invalid_explicit_numbers_fail_even_at_the_direct_preview_entry() {
    let catalog = Catalog::from_json(INPUT).unwrap();
    let model = catalog.resolve("lab/editor").unwrap();
    let adapter = HttpAdapter::api_key(model, "offline-only").unwrap();
    for (limit, temp) in [(0, 1.0), (2049, 1.0), (1, f64::NAN), (1, 2.1)] {
        let g = Generation {
            max_output_tokens: Some(limit),
            temperature: Some(temp),
            ..Default::default()
        };
        assert_eq!(preview(&adapter, model, &g), Err(CallError::InvalidInput));
    }
}
#[test]
fn removal_restores_original_defaults_without_moving_credentials() {
    use loushang::ai::{Authentication, CatalogLayers, Defaults};
    let user = CatalogLayers {
        user: &[INPUT],
        ..Default::default()
    }
    .build()
    .unwrap();
    let old = user.resolve("lab/editor").unwrap();
    let adapter = HttpAdapter::api_key(old, "offline-only").unwrap();
    let replacement =
        include_str!("../data/lab.json").replace("lab:west:writer", "lab:west:editor");
    let project = CatalogLayers {
        user: &[INPUT],
        project: &[&replacement],
    }
    .build()
    .unwrap();
    let current = project.get(old.id()).unwrap();
    assert_eq!(current.defaults(), &Defaults::default());
    assert_eq!(current.upstream_id(), "editor");
    assert_eq!(current.authentication(), &Authentication::Explicit);
    assert_eq!(
        preview(&adapter, current, &Generation::default()),
        Err(CallError::Authentication)
    );
    let bad = INPUT.replace("0.4", "\"DO_NOT_ECHO\"");
    let failure = CatalogLayers {
        user: &[INPUT],
        project: &[&bad],
    }
    .build()
    .unwrap_err();
    assert!(matches!(
        failure,
        loushang::ai::CatalogError::InvalidData { .. }
    ));
    assert!(!format!("{failure} {failure:?}").contains("DO_NOT_ECHO"));
    let restored = CatalogLayers {
        user: &[INPUT],
        ..Default::default()
    }
    .build()
    .unwrap();
    assert_eq!(restored.get(old.id()).unwrap(), old);
    assert_eq!(old.defaults().temperature, Some(0.4));
    assert_eq!(current.defaults(), &Defaults::default());
}

#[tokio::test]
async fn custom_consumer_sees_suggestions_separately_from_explicit_options() {
    use loushang::ai::{CallOptions, Output, Part, Stop, complete};
    struct Inspect;
    #[async_trait::async_trait]
    impl Adapter for Inspect {
        fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
            assert_eq!(r.model.upstream_id(), "editor-v2");
            assert_eq!(r.model.defaults().context_window, Some(4096));
            assert_eq!(r.model.defaults().temperature, Some(0.4));
            assert_eq!(r.generation.temperature, None);
            assert_eq!(r.model.defaults().max_output_tokens, Some(512));
            assert_eq!(r.generation.max_output_tokens, Some(256));
            Ok(Value::Null)
        }
        async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
            out.emit(Part::Text("checked".into())).await?;
            out.emit(Part::End(Stop::Complete)).await
        }
    }
    let catalog = Catalog::from_json(INPUT).unwrap();
    let model = catalog.resolve("lab/editor").unwrap();
    let mut opts = CallOptions::with_adapter(Inspect);
    opts.generation.max_output_tokens = Some(256);
    let reply = complete(model, Context::user("offline"), opts)
        .await
        .unwrap();
    assert_eq!(reply.text, "checked");
}

#[test]
fn explicit_limits_follow_model_capability_and_messages_require_a_bounded_limit() {
    let narrow = INPUT.replace("4096", "512");
    let catalog = Catalog::from_json(&narrow).unwrap();
    let model = catalog.resolve("lab/editor").unwrap();
    let a = HttpAdapter::api_key(model, "offline-only").unwrap();
    let g = Generation {
        max_output_tokens: Some(900),
        ..Default::default()
    };
    assert_eq!(preview(&a, model, &g).unwrap()["body"]["max_tokens"], 900);
    let messages = include_str!("../data/lab.json")
        .replace("openai-completions", "anthropic-messages")
        .replace("8192", "800");
    let catalog = Catalog::from_json(&messages).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let a = HttpAdapter::api_key(model, "offline-only").unwrap();
    assert_eq!(
        preview(&a, model, &Generation::default()).unwrap()["body"]["max_tokens"],
        800
    );
}

#[test]
fn all_reference_defaults_are_honored_or_have_a_declared_exception() {
    use loushang::ai::{Authentication, Protocol};
    let source: Value = serde_json::from_str(include_str!("../data/models.json")).unwrap();
    let catalog = Catalog::builtin().unwrap();
    let mut routes = 0;
    for model in catalog.models() {
        let id = model.id();
        let endpoint = &source["providers"][id.provider()]["endpoints"][id.endpoint()];
        let raw = &endpoint["models"][id.model()];
        let expected = |field: &str| {
            raw["defaults"]
                .get(field)
                .unwrap_or(&endpoint["defaults"][field])
        };
        let hint = |field: &str| {
            raw["adapter"]
                .get(field)
                .unwrap_or(&endpoint["adapter"][field])
        };
        let a = match model.authentication() {
            Authentication::OAuthBearer => HttpAdapter::bearer(model, "offline-only"),
            _ => HttpAdapter::api_key(model, "offline-only"),
        }
        .unwrap();
        let prepared = preview(&a, model, &Generation::default()).unwrap();
        let body = &prepared["body"];
        assert_eq!(
            body["model"],
            raw["upstreamId"].as_str().unwrap_or(id.model())
        );
        assert_eq!(&body["temperature"], expected("temperature"));
        let limit = [&raw["defaults"], &endpoint["defaults"]]
            .into_iter()
            .find_map(|d| {
                d["maxOutputTokens"]
                    .as_u64()
                    .or_else(|| d["maxTokens"].as_u64())
            });
        let effort = expected("reasoningEffort");
        match model.protocol() {
            Protocol::OpenAiCompletions => {
                let field = hint("maxOutputTokensField")
                    .as_str()
                    .unwrap_or("max_tokens");
                assert_eq!(body[field].as_u64(), limit);
                if hint("reasoningEffort") == false {
                    assert!(body.get("reasoning_effort").is_none())
                } else {
                    assert_eq!(&body["reasoning_effort"], effort)
                }
            }
            Protocol::OpenAiResponses => {
                if hint("maxOutputTokens") == false {
                    assert!(body.get("max_output_tokens").is_none())
                } else {
                    assert_eq!(body["max_output_tokens"].as_u64(), limit)
                }
                assert_eq!(&body["reasoning"]["effort"], effort);
            }
            Protocol::AnthropicMessages => {
                let cap = model.capabilities();
                let expected_limit =
                    limit.unwrap_or(cap.max_tokens.unwrap_or(cap.context_window).min(4096));
                assert_eq!(body["max_tokens"], expected_limit);
                if hint("thinkingMode") == "adaptive" {
                    assert_eq!(&body["output_config"]["effort"], effort)
                }
            }
            _ => panic!("missing protocol check"),
        }
        routes += 1;
    }
    assert_eq!(routes, 44);
}
