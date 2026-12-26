//! Test full records so the old decoder can actually accept the sequence.
use super::{CatalogError, trusted};
use serde_json::{Value, json};

const ENDPOINT: &str = "/providers/fiction/endpoints/west";
const MODEL: &str = "/providers/fiction/endpoints/west/models/editor";
fn fixture() -> Value {
    let external: Value =
        serde_json::from_str(include_str!("../../../../data/route.json")).unwrap();
    let mut caps = external["bindings"][0]["capabilities"].clone();
    caps["reasoningRequired"] = json!(false);
    caps["reasoningEfforts"] = json!([]);
    caps["providerCompaction"] = Value::Null;
    let auth = json!({"kind":"oauth","header":"Authorization","prefix":"Bearer "});
    let editor = json!({
        "family":"f","knowledge":"k","alias":"e","lastUpdated":"now","upstreamId":"edit",
        "auth":auth,"displayName":"Editor","capabilities":caps,"defaults":{},
        "pricing":{"currency":"USD","input":1,"output":2,"cacheRead":null,"cacheWrite":null},
        "adapter":{"strictSchema":true}
    });
    let west = json!({
        "displayName":"West","docs":"guide","preferred":true,"defaults":{},
        "api":"openai-completions","baseUrl":"https://fiction.example.org",
        "region":"us","lane":"standard","baseUrlEnv":"TEST_HOST","auth":auth,
        "headers":{"originator":"DONT_ECHO"},"adapter":{"strictSchema":false},
        "models":{"editor":editor}
    });
    json!({"providers":{"fiction":{"displayName":"Fiction","website":"home",
          "auth":auth,"endpoints":{"west":west}}}})
}

fn ordered(value: &Value, fields: &str) -> Value {
    let keys: Vec<_> = fields.split_whitespace().collect();
    assert_eq!(value.as_object().unwrap().len(), keys.len());
    Value::Array(
        keys.into_iter()
            .map(|k| value.get(k).unwrap().clone())
            .collect(),
    )
}

#[test]
fn each_trusted_record_requires_names_even_when_all_values_are_in_order() {
    let good = fixture();
    let catalog = trusted(&good.to_string()).unwrap();
    assert!(catalog.resolve("fiction:west:editor").unwrap().is_builtin());
    let auth = "kind header prefix";
    let mut wrong = Vec::new();
    for (base, tail, fields) in [
        ("", "", "providers"),
        (
            "/providers/fiction",
            "",
            "displayName website auth endpoints",
        ),
        (
            ENDPOINT,
            "",
            "displayName docs preferred defaults api baseUrl region lane baseUrlEnv auth headers adapter models",
        ),
        (
            MODEL,
            "",
            "family knowledge alias lastUpdated upstreamId auth displayName capabilities defaults pricing adapter",
        ),
        ("/providers/fiction", "/auth", auth),
        (ENDPOINT, "/auth", auth),
        (MODEL, "/auth", auth),
        (ENDPOINT, "/defaults", ""),
        (MODEL, "/defaults", ""),
        (
            MODEL,
            "/capabilities",
            "contextWindow maxTokens stream toolUse input output reasoning reasoningRequired reasoningEfforts structuredOutput attachment temperature providerCompaction",
        ),
        (
            MODEL,
            "/pricing",
            "currency input output cacheRead cacheWrite",
        ),
    ] {
        let pointer = format!("{base}{tail}");
        let mut draft = good.clone();
        let entry = draft.pointer_mut(&pointer).unwrap();
        let sequence = ordered(entry, fields);
        *entry = json!("marker");
        let text = draft
            .to_string()
            .replace("\"marker\"", &format!("\n  {sequence}"));
        let result = trusted(&text).err();
        println!("{pointer:?}: {result:?}");
        if result != Some(CatalogError::InvalidData { line: 2, column: 2 }) {
            wrong.push(pointer);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
fn dynamic_maps_reject_sequences_and_escaped_duplicate_names() {
    let good = fixture();
    for (base, key, alias) in [
        ("", "providers", "ficti\\u006fn"),
        ("/providers/fiction", "endpoints", "we\\u0073t"),
        (ENDPOINT, "models", "edit\\u006fr"),
        (ENDPOINT, "headers", "origina\\u0074or"),
        (ENDPOINT, "adapter", "strict\\u0053chema"),
        (MODEL, "adapter", "strict\\u0053chema"),
    ] {
        let mut draft = good.clone();
        let slot = &mut draft.pointer_mut(base).unwrap()[key];
        let map = slot.take();
        let value = map.as_object().unwrap().values().next().unwrap();
        *slot = json!("marker");
        let duplicate = format!(
            "{},\"{alias}\":{value}}}",
            map.to_string().strip_suffix('}').unwrap()
        );
        for raw in ["[]", &duplicate] {
            let text = draft
                .to_string()
                .replace("\"marker\"", &format!("\n   {raw}"));
            let error = trusted(&text).unwrap_err();
            assert!(
                matches!(error,CatalogError::InvalidData{line:2,column} if column>0),
                "{base}/{key} {error:?}"
            );
            assert!(!format!("{error:?} {error}").contains("DONT_ECHO"));
        }
    }
}

#[test]
fn protocol_errors_are_semantic_even_if_overridden() {
    for base in [ENDPOINT, MODEL] {
        for invalid in [
            json!({"strictSchema":null}),
            json!({"strictSchema":"yes"}),
            json!({"thinkingMode":"adaptive"}),
            json!({"extra":true}),
        ] {
            let mut data = fixture();
            data.pointer_mut(base).unwrap()["adapter"] = invalid;
            assert_eq!(
                trusted(&data.to_string()).unwrap_err(),
                CatalogError::InvalidCatalog
            );
        }
    }
}
