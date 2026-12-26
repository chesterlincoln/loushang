use loushang::ai::{Catalog, CatalogError, ModelId};

#[test]
fn restoration_never_falls_back_to_a_different_endpoint() {
    let c = Catalog::builtin().unwrap();
    let found = c.resolve("deepseek/deepseek-v4-pro").unwrap();
    let retired: ModelId = "deepseek:retired:deepseek-v4-pro".parse().unwrap();
    assert_eq!(found.id().provider(), retired.provider());
    assert_eq!(found.id().model(), retired.model());
    assert_ne!(found.id().endpoint(), retired.endpoint());
    assert_eq!(c.get(&retired).unwrap_err(), CatalogError::NotFound);
    assert_eq!(
        c.resolve(&retired.to_string()).unwrap_err(),
        CatalogError::NotFound
    );
}

#[test]
fn case_and_punctuation_are_not_normalized() {
    let spelling = "Lab.A:west_2:chat-v1";
    let original: ModelId = spelling.parse().unwrap();
    assert_eq!(original.to_string(), spelling);
    assert_ne!(original, spelling.to_lowercase().parse().unwrap());
}

#[test]
fn exact_queries_match_typed_lookups_for_every_binding() {
    let catalog = Catalog::builtin().unwrap();
    for model in catalog.models() {
        let full = model.id().to_string();
        let parsed = full.parse::<ModelId>().unwrap();
        assert!(std::ptr::eq(
            catalog.resolve(&full).unwrap(),
            catalog.get(&parsed).unwrap()
        ));
    }
    for selector in [
        "deepseek:线路:deepseek-v4-pro",
        "服务/模型",
        "p:ｅ:m",
        "a:b:c\0",
    ] {
        assert_eq!(
            catalog.resolve(selector).unwrap_err(),
            CatalogError::InvalidSelector
        );
        assert_eq!(
            selector.parse::<ModelId>(),
            Err(CatalogError::InvalidSelector)
        );
    }
    for selector in [
        "DeepSeek/deepseek-v4-pro",
        "deepseek:Openai-completions:deepseek-v4-pro",
    ] {
        assert_eq!(
            catalog.resolve(selector).unwrap_err(),
            CatalogError::NotFound
        );
    }
}
