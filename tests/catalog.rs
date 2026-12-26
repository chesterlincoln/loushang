use loushang::ai::{Catalog, CatalogError, Protocol};

#[test]
fn ambiguous_choice_lists_both_channels_without_selecting_one() {
    let catalog = Catalog::builtin().unwrap();
    let Err(CatalogError::Ambiguous(options)) = catalog.resolve("kimi-code/kimi-for-coding") else {
        panic!("both endpoints must be selectable")
    };
    assert_eq!(
        options.iter().map(ToString::to_string).collect::<Vec<_>>(),
        [
            "kimi-code:kimi-code-anthropic:kimi-for-coding",
            "kimi-code:kimi-code-openai:kimi-for-coding",
        ]
    );
    let saved = options[0].to_string();
    let reopened = Catalog::builtin().unwrap();
    let bound = reopened.resolve(&saved).unwrap();
    assert_eq!(bound.id(), &options[0]);
    assert_eq!(bound.protocol(), Protocol::AnthropicMessages);
}

#[test]
fn unique_shorthand_round_trips_without_credential_access() {
    let catalog = Catalog::builtin().unwrap();
    for choice in ["deepseek:deepseek-v4-pro", "deepseek/deepseek-v4-pro"] {
        let m = catalog.resolve(choice).unwrap();
        assert_eq!(
            m.id().to_string(),
            "deepseek:openai-completions:deepseek-v4-pro"
        );
        assert!(m.capabilities().stream && m.capabilities().tool_use);
    }
}

#[test]
fn invalid_and_unavailable_are_different_failures() {
    let catalog = Catalog::builtin().unwrap();
    for bad in ["", "one", ":m", "a::c", "a/b:c", "a:b:c:d", "a: b"] {
        assert_eq!(
            catalog.resolve(bad).unwrap_err(),
            CatalogError::InvalidSelector
        );
    }
    assert_eq!(
        catalog
            .resolve("deepseek:gone:deepseek-v4-pro")
            .unwrap_err(),
        CatalogError::NotFound
    );
}

#[test]
fn persisted_id_is_strict_and_independent_of_registry_contents() {
    use loushang::ai::ModelId;
    let catalog = Catalog::builtin().unwrap();
    let ids: Vec<_> = catalog.models().map(|m| m.id()).collect();
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    for id in ids {
        let parsed = id.to_string().parse::<ModelId>().unwrap();
        assert_eq!(&parsed, id);
        assert_eq!(catalog.get(&parsed).unwrap().id(), id);
    }
    let old = "deepseek:removed:deepseek-v4-pro".parse().unwrap();
    assert_eq!(catalog.get(&old).unwrap_err(), CatalogError::NotFound);
    for bad in [
        "a:b", "a/b", "a/b:c:d", "a:b:c/d", "a::c", "a:b:c:d", "a:b:#", "a:b:c\n",
    ] {
        assert_eq!(bad.parse::<ModelId>(), Err(CatalogError::InvalidSelector));
    }
}

#[test]
fn explicit_overlay_cannot_redirect_an_existing_choice() {
    const LAB: &str = include_str!("../data/lab.json");
    let original = Catalog::builtin().unwrap();
    let next = original.with_json(LAB).unwrap();
    assert_eq!(
        original.resolve("lab:writer").unwrap_err(),
        CatalogError::NotFound
    );
    let id = next.resolve("lab:writer").unwrap().id().clone();
    assert_eq!(next.get(&id).unwrap().display_name(), "Writer");
    assert_eq!(next.models().count(), original.models().count() + 1);
    assert!(next.with_json(LAB).is_err());
    assert!(
        original
            .with_json(&LAB.replace("lab:west:", "deepseek:openai-completions:"))
            .is_err()
    );
    assert_eq!(next.resolve("lab:writer").unwrap().id(), &id);
}

#[test]
fn external_data_fails_closed_without_echoing_input() {
    const LAB: &str = include_str!("../data/lab.json");
    for broken in [
        LAB.replace("https://", "http://"),
        LAB.replace("https://", "https://secret@"),
        LAB.replace("/v1", "/v1?token=secret"),
        LAB.replace("8192", "0"),
        LAB.replace("8192", "8192, \"contextWindow\": 999"),
        LAB.replace("8192", "8192, \"typo\": true"),
        LAB.replace(
            "\"id\":",
            "\"headers\": {\"Authorization\":\"secret\"}, \"id\":",
        ),
        LAB.replace("openai-completions", "unsupported"),
    ] {
        let Err(err) = Catalog::from_json(&broken) else {
            panic!("invalid declarations must fail");
        };
        assert!(!format!("{err:?} {err}").contains("secret"));
    }
}

#[test]
fn replacement_snapshot_cannot_silently_retarget_a_saved_selection() {
    let input = include_str!("../data/lab.json");
    let old = Catalog::from_json(input).unwrap();
    let saved = old.resolve("lab/writer").unwrap().id();
    let fresh = Catalog::from_json(&input.replace(":west:", ":east:")).unwrap();
    assert_eq!(fresh.get(saved).unwrap_err(), CatalogError::NotFound);
    assert_eq!(fresh.resolve("lab/writer").unwrap().id().endpoint(), "east");
    assert_eq!(
        fresh.resolve("Lab/writer").unwrap_err(),
        CatalogError::NotFound
    );
    assert!(
        fresh.models().all(|m| !m.is_builtin()
            && matches!(m.authentication(), loushang::ai::Authentication::Explicit))
    );
}

#[test]
fn every_builtin_route_retains_source_metadata() {
    let source: serde_json::Value =
        serde_json::from_str(include_str!("../data/models.json")).unwrap();
    let catalog = Catalog::builtin().unwrap();
    let providers = source["providers"].as_object().unwrap();
    let mut endpoints = 0;
    let mut count = 0;
    for (provider, p) in providers {
        for (endpoint, e) in p["endpoints"].as_object().unwrap() {
            endpoints += 1;
            for (model, m) in e["models"].as_object().unwrap() {
                count += 1;
                let identity = format!("{provider}:{endpoint}:{model}");
                let bound = catalog.resolve(&identity).unwrap();
                assert!(bound.is_builtin());
                assert_eq!(bound.id().to_string(), identity);
                assert_eq!(
                    bound.upstream_id(),
                    m["upstreamId"].as_str().unwrap_or(model)
                );
                assert_eq!(bound.base_url(), e["baseUrl"]);
                assert_eq!(bound.protocol().to_string(), e["api"]);
                assert_eq!(bound.display_name(), m["displayName"]);
                assert_eq!(
                    bound.capabilities().context_window,
                    m["capabilities"]["contextWindow"].as_u64().unwrap()
                );
                assert_eq!(
                    bound.capabilities().tool_use,
                    m["capabilities"]["toolUse"].as_bool().unwrap()
                );
                assert_eq!(
                    bound.pricing().map(|p| p.currency.as_str()),
                    m["pricing"]["currency"].as_str()
                );
                assert_eq!(
                    bound.defaults().reasoning_effort.as_deref(),
                    m["defaults"]["reasoningEffort"]
                        .as_str()
                        .or_else(|| e["defaults"]["reasoningEffort"].as_str())
                );
            }
        }
    }
    assert_eq!(
        (providers.len(), endpoints, count, catalog.models().len()),
        (12, 14, 44, 44)
    );
}

#[test]
fn provider_auth_is_not_implicitly_shared_with_an_overlay() {
    use loushang::ai::Authentication::*;
    let input = include_str!("../data/lab.json").replace("lab:", "deepseek:");
    let catalog = Catalog::builtin().unwrap().with_json(&input).unwrap();
    assert_eq!(
        catalog.resolve("deepseek:writer").unwrap().authentication(),
        &Explicit
    );
    assert_eq!(
        catalog
            .resolve("openai:coding-responses:gpt-6.3-astra")
            .unwrap()
            .authentication(),
        &OAuthBearer
    );
    assert!(
        matches!(catalog.resolve("deepseek:deepseek-v4-pro").unwrap().authentication(),
        ApiKey{variables,..} if variables == &["DEEPSEEK_API_KEY"])
    );
}

#[test]
fn same_endpoint_with_different_address_or_protocol_rejects_whole_update() {
    let input = include_str!("../data/lab.json");
    let base = Catalog::from_json(input).unwrap();
    let next = input.replace("writer", "editor");
    for conflict in [
        next.replace("inference.", "other."),
        next.replace("openai-completions", "openai-responses"),
    ] {
        assert_eq!(
            base.with_json(&conflict).unwrap_err(),
            CatalogError::EndpointConflict
        );
        assert_eq!(base.models().len(), 1);
    }
    assert_eq!(base.with_json(&next).unwrap().models().len(), 2);
}

#[test]
fn repeated_input_and_invalid_capabilities_leave_the_snapshot_intact() {
    let input = include_str!("../data/lab.json");
    let record = &serde_json::from_str::<serde_json::Value>(input).unwrap()["bindings"][0];
    let duplicated = serde_json::json!({"bindings":[record, record]}).to_string();
    let catalog = Catalog::from_json(input).unwrap();
    let saved = catalog.resolve("lab:writer").unwrap();
    for broken in [
        duplicated,
        r#"{"bindings":[]}"#.into(),
        input.replace("8192", "8192, \"maxTokens\": 8193"),
        input.replace(
            "\"reasoning\": false",
            "\"reasoning\": false, \"reasoningRequired\": true",
        ),
        input.replace("8192", "8192, \"providerCompaction\": \"openai-responses\""),
        input.replace(
            "\"id\":",
            "\"pricing\":{\"input\":-1,\"output\":0,\"currency\":\"USD\"}, \"id\":",
        ),
        input.replace("\"id\":", "\"defaults\":{\"maxOutputTokens\":0}, \"id\":"),
        input.replace("\"id\":", "\"adapter\":{}, \"id\":"),
    ] {
        assert!(Catalog::from_json(&broken).is_err());
        assert!(catalog.with_json(&broken).is_err());
        assert!(std::ptr::eq(saved, catalog.get(saved.id()).unwrap()));
    }
}
