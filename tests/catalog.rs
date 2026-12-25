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
