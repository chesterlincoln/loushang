use loushang::ai::{Catalog, CatalogError};
use serde_json::{Value, json};

const DOCUMENT: &str = include_str!("../data/lab.json");

#[test]
fn invalid_or_repeated_capabilities_never_replace_the_working_catalog() {
    let original = Catalog::builtin().unwrap();
    let mut accepted = vec![];
    for (name, value) in [
        ("input", json!(["text", "text"])),
        ("output", json!(["text", "text"])),
        ("input", json!([])),
        ("reasoningEfforts", json!(["high", "high"])),
        ("providerCompaction", json!("anthropic-messages")),
        ("maxTokens", json!(8200)),
        ("stream", json!("DO_NOT_ECHO")),
    ] {
        let mut data: Value = serde_json::from_str(DOCUMENT).unwrap();
        let cap = &mut data["bindings"][0]["capabilities"];
        if name == "reasoningEfforts" {
            cap["reasoning"] = true.into();
        }
        cap[name] = value;
        match original.with_json(&data.to_string()) {
            Ok(_) => accepted.push(name),
            Err(err) => {
                if name == "stream" {
                    assert!(matches!(err, CatalogError::InvalidData {line:1,column} if column>0));
                } else {
                    assert_eq!(err, CatalogError::InvalidCatalog);
                }
                assert!(!format!("{err:?} {err}").contains("DO_NOT_ECHO"));
            }
        }
        assert_eq!(original.models().len(), 44);
        assert_eq!(
            original.resolve("lab/writer").unwrap_err(),
            CatalogError::NotFound
        );
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}

#[test]
fn unknown_rates_and_zero_cost_are_distinct() {
    let missing = Catalog::from_json(DOCUMENT).unwrap();
    assert!(missing.resolve("lab/writer").unwrap().pricing().is_none());
    let mut data: Value = serde_json::from_str(DOCUMENT).unwrap();
    data["bindings"][0]["pricing"] = json!({"input":0,"output":0,"currency":"USD"});
    let free = Catalog::from_json(&data.to_string()).unwrap();
    let rates = free.resolve("lab/writer").unwrap().pricing().unwrap();
    assert_eq!(
        (
            rates.input,
            rates.output,
            rates.cache_read,
            rates.cache_write
        ),
        (0., 0., None, None)
    );
    for (name, value) in [
        ("currency", json!("usd")),
        ("currency", json!("US")),
        ("input", json!(-1)),
        ("output", json!(-0.1)),
        ("cacheRead", json!(-1)),
        ("cacheWrite", json!(-1)),
        ("cacheWrite", json!("DO_NOT_ECHO")),
    ] {
        let mut invalid = data.clone();
        invalid["bindings"][0]["pricing"][name] = value;
        let error = Catalog::from_json(&invalid.to_string()).unwrap_err();
        if invalid["bindings"][0]["pricing"][name] == "DO_NOT_ECHO" {
            assert!(matches!(error,CatalogError::InvalidData{line:1,column} if column>0));
        } else {
            assert_eq!(error, CatalogError::InvalidCatalog);
        }
        assert!(!format!("{error:?} {error}").contains("DO_NOT_ECHO"));
    }
}

#[test]
fn syntax_errors_explain_where_and_never_repeat_bad_values() {
    let malformed = DOCUMENT.replace("\"stream\": true", "\"stream\": \"DO_NOT_ECHO\"");
    let line = malformed
        .lines()
        .position(|line| line.contains("DO_NOT_ECHO"))
        .unwrap()
        + 1;
    let err = Catalog::from_json(&malformed).unwrap_err();
    assert!(matches!(err,CatalogError::InvalidData{line:l,column:c} if l==line && c>0));
    assert!(err.to_string().contains(&format!("行 {line}")));
    assert!(!format!("{err:?} {err}").contains("DO_NOT_ECHO"));
    let conflict = DOCUMENT.replace("8192", "0");
    assert_eq!(
        Catalog::from_json(&conflict).unwrap_err(),
        CatalogError::InvalidCatalog
    );
}

#[test]
fn optional_nulls_are_distinct_from_malformed_declarations() {
    let mut data: Value = serde_json::from_str(DOCUMENT).unwrap();
    data["bindings"][0]["pricing"] =
        json!({"input":3.5,"output":7.0,"currency":"CNY","cacheRead":0.0,"cacheWrite":null});
    data["bindings"][0]["capabilities"]["maxTokens"] = Value::Null;
    data["bindings"][0]["capabilities"]["providerCompaction"] = Value::Null;
    let catalog = Catalog::from_json(&data.to_string()).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let price = model.pricing().unwrap();
    assert_eq!((price.cache_read, price.cache_write), (Some(0.), None));
    assert_eq!(
        (
            model.capabilities().max_tokens,
            model.capabilities().provider_compaction
        ),
        (None, None)
    );
    data["bindings"][0]["pricing"] = Value::Null;
    assert!(
        Catalog::from_json(&data.to_string())
            .unwrap()
            .resolve("lab/writer")
            .unwrap()
            .pricing()
            .is_none()
    );
    for field in ["upstreamId", "region", "lane", "defaults"] {
        let mut invalid = data.clone();
        invalid["bindings"][0][field] = Value::Null;
        assert!(matches!(
            Catalog::from_json(&invalid.to_string()),
            Err(CatalogError::InvalidData { .. })
        ));
    }
}

#[test]
fn non_finite_rate_cannot_be_published() {
    let text = DOCUMENT.replace(
        "\"displayName\":",
        r#""pricing":{"currency":"USD","input":1e999,"output":1},"displayName":"#,
    );
    assert_ne!(text, DOCUMENT);
    assert!(
        matches!(Catalog::from_json(&text),Err(CatalogError::InvalidData{line,column}) if line>0 && column>0)
    );
}

#[test]
fn repeated_values_have_the_same_result_in_every_external_entry_point() {
    use loushang::ai::CatalogLayers;
    let original = Catalog::builtin().unwrap();
    for name in ["input", "output", "reasoningEfforts"] {
        let mut input: Value = serde_json::from_str(DOCUMENT).unwrap();
        let caps = &mut input["bindings"][0]["capabilities"];
        caps["reasoning"] = true.into();
        let item = if name == "reasoningEfforts" {
            "high"
        } else {
            "text"
        };
        caps[name] = json!([item, item]);
        let text = input.to_string();
        for result in [
            Catalog::from_json(&text),
            original.with_json(&text),
            CatalogLayers {
                user: &[&text],
                project: &[DOCUMENT],
            }
            .build(),
            CatalogLayers {
                user: &[DOCUMENT],
                project: &[&text],
            }
            .build(),
        ] {
            assert_eq!(result.unwrap_err(), CatalogError::InvalidCatalog);
        }
    }
    assert_eq!(original.models().len(), 44);
}
