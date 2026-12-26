//! Synthetic trusted fixtures enter only through this private test boundary.
use super::trusted;
use crate::ai::{Authentication, Catalog, CatalogError, HttpAdapter};
use serde_json::{Value, json};

const MODEL: &str = "/providers/deepseek/endpoints/openai-completions/models/deepseek-v4-pro";
const ENDPOINT: &str = "/providers/deepseek/endpoints/openai-completions";
const PROVIDER: &str = "/providers/deepseek";

fn fixture() -> Value {
    let mut data: Value =
        serde_json::from_str(include_str!("../../../../data/models.json")).unwrap();
    data["providers"]
        .as_object_mut()
        .unwrap()
        .retain(|name, _| name == "deepseek");
    data
}

fn key(name: &str) -> Value {
    json!({"kind":"apiKey","apiKeyEnv":name,"header":"Authorization","prefix":"Bearer "})
}
fn oauth() -> Value {
    json!({"kind":"oauth","header":"Authorization","prefix":"Bearer "})
}
fn declare(data: &mut Value, at: &str, auth: Value) {
    data.pointer_mut(at).unwrap()["auth"] = auth;
}
fn effective(data: &Value, id: &str) -> Authentication {
    trusted(&data.to_string())
        .unwrap()
        .resolve(id)
        .unwrap()
        .authentication()
        .clone()
}

#[test]
fn model_wins_as_a_unit_without_changing_siblings() {
    let mut data = fixture();
    declare(&mut data, PROVIDER, key("ROOT"));
    declare(&mut data, ENDPOINT, key("ROUTE"));
    declare(
        &mut data,
        MODEL,
        json!({"kind":"apiKey","apiKeyEnvs":["FIRST","SECOND"],"header":"x-api-key","prefix":""}),
    );
    let sibling = "deepseek/deepseek-flash";
    let chosen = "deepseek/deepseek-v4-pro";
    assert_eq!(
        effective(&data, chosen),
        Authentication::ApiKey {
            variables: vec!["FIRST".into(), "SECOND".into()],
            header: "x-api-key".into(),
            prefix: "".into()
        }
    );
    assert!(
        matches!(effective(&data,sibling),Authentication::ApiKey{variables,..} if variables==["ROUTE"])
    );
    declare(&mut data, MODEL, oauth());
    let catalog = trusted(&data.to_string()).unwrap();
    let bound = catalog.resolve(chosen).unwrap();
    assert_eq!(bound.authentication(), &Authentication::OAuthBearer);
    assert!(HttpAdapter::api_key(bound, "test-only").is_err());
    assert!(HttpAdapter::bearer(bound, "test-only").is_ok());
    data.pointer_mut(ENDPOINT)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("auth");
    assert!(
        matches!(effective(&data,sibling),Authentication::ApiKey{variables,..} if variables==["ROOT"])
    );
    data.pointer_mut(PROVIDER)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("auth");
    assert_eq!(effective(&data, sibling), Authentication::Explicit);
    assert_eq!(effective(&data, chosen), Authentication::OAuthBearer);
}

#[test]
fn invalid_auth_is_never_skipped_even_if_shadowed() {
    let mut invalid = vec![
        Value::Null,
        json!({}),
        json!("DO_NOT_ECHO"),
        key(""),
        key("9NAME"),
        key("DO_NOT_ECHO\n"),
        key("A-B"),
    ];
    for (field, v) in [
        ("header", json!("Host")),
        ("prefix", json!("Bearer\r\n")),
        ("apiKeyEnvs", json!(["EXTRA"])),
        ("unknown", json!("DO_NOT_ECHO")),
        ("apiKeyEnv", Value::Null),
        ("kind", json!("other")),
    ] {
        let mut auth = key("KEY");
        auth[field] = v;
        invalid.push(auth);
    }
    for list in [
        json!([]),
        json!(["A", "A"]),
        json!(["A", 3]),
        json!(["A", ""]),
    ] {
        invalid.push(
            json!({"kind":"apiKey","header":"Authorization","prefix":"Bearer ","apiKeyEnvs":list}),
        );
    }
    let mut extra = oauth();
    extra["apiKeyEnv"] = json!("DO_NOT_ECHO");
    invalid.push(extra);
    for at in [MODEL, ENDPOINT, PROVIDER] {
        for auth in &invalid {
            let mut data = fixture();
            declare(&mut data, MODEL, key("MODEL"));
            declare(&mut data, ENDPOINT, oauth());
            declare(&mut data, at, auth.clone());
            let error = trusted(&data.to_string()).unwrap_err();
            assert!(matches!(
                error,
                CatalogError::InvalidData { .. } | CatalogError::InvalidCatalog
            ));
            assert!(!format!("{error:?} {error}").contains("DO_NOT_ECHO"));
        }
    }
}

#[test]
fn untrusted_inputs_cannot_name_credential_sources() {
    let mut input: Value = serde_json::from_str(include_str!("../../../../data/lab.json")).unwrap();
    let original = Catalog::builtin().unwrap();
    for field in ["auth", "apiKeyEnv", "headers"] {
        input["bindings"][0][field] = key("DO_NOT_ECHO");
        let text = input.to_string();
        assert!(Catalog::from_json(&text).is_err());
        assert!(original.with_json(&text).is_err());
        input["bindings"][0].as_object_mut().unwrap().remove(field);
    }
    assert_eq!(original.models().len(), 44);
}

#[test]
fn repeated_declarations_fail_before_publication() {
    // Value would erase duplicate keys. Exercise the original JSON directly.
    let text = fixture().to_string();
    for name in [
        "deepseek",
        "openai-completions",
        "deepseek-v4-pro",
        "auth",
        "kind",
        "apiKeyEnv",
    ] {
        let prefix = format!("\"{name}\":");
        let start = text.find(&prefix).unwrap() + prefix.len();
        let mut stream = serde_json::Deserializer::from_str(&text[start..]).into_iter::<Value>();
        let value = stream.next().unwrap().unwrap();
        let duplicate = text.replacen(&prefix, &format!("{prefix}{value},{prefix}"), 1);
        assert!(trusted(&duplicate).is_err(), "{name} accepted twice");
    }
}

#[test]
fn credential_headers_are_never_static_and_explicit_cannot_read_env() {
    let mut data = fixture();
    data.pointer_mut(PROVIDER)
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("auth");
    let catalog = trusted(&data.to_string()).unwrap();
    for route in catalog.models() {
        assert_eq!(route.authentication(), &Authentication::Explicit);
        assert!(matches!(
            HttpAdapter::from_env(route),
            Err(crate::ai::CallError::Authentication)
        ));
    }
    for name in ["Authorization", "authorization", "X-API-Key", "x-api-key"] {
        data.pointer_mut(ENDPOINT).unwrap()["headers"] = json!({(name):"DO_NOT_ECHO"});
        let error = trusted(&data.to_string()).unwrap_err();
        assert!(!format!("{error} {error:?}").contains("DO_NOT_ECHO"));
    }
}

#[test]
fn empty_branches_cannot_hide_invalid_auth() {
    let mut data = fixture();
    data["providers"]["other"] = json!({"auth":key("9BAD"),"endpoints":{}});
    assert!(trusted(&data.to_string()).is_err());
    let mut data = fixture();
    let mut copy = data.pointer(ENDPOINT).unwrap().clone();
    copy["models"] = json!({});
    copy["auth"] = key("9BAD");
    data.pointer_mut(PROVIDER).unwrap()["endpoints"]["other"] = copy;
    assert!(trusted(&data.to_string()).is_err());
    let empty = &mut data.pointer_mut(PROVIDER).unwrap()["endpoints"]["other"];
    empty["auth"] = oauth();
    empty["headers"] = json!({"Authorization":"DO_NOT_ECHO"});
    assert!(trusted(&data.to_string()).is_err());
}

#[test]
fn environment_lookup_is_confined_to_the_effective_declaration() {
    // Avoid global environment mutations during parallel tests.
    let mut data = fixture();
    declare(&mut data, PROVIDER, key("FAKE_PARENT"));
    declare(&mut data, ENDPOINT, key("FAKE_ENDPOINT"));
    declare(&mut data, MODEL, key("FAKE_MODEL"));
    let catalog = trusted(&data.to_string()).unwrap();
    let id = "deepseek/deepseek-v4-pro";
    let model = catalog.resolve(id).unwrap();
    if std::env::var_os("LOUSHANG_AUTH_TEST_CHILD").is_none() {
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", std::thread::current().name().unwrap()])
            .env_clear()
            .env("LOUSHANG_AUTH_TEST_CHILD", "1")
            .env("FAKE_PARENT", "synthetic")
            .env("FAKE_ENDPOINT", "synthetic")
            .output()
            .unwrap();
        assert!(child.status.success());
        assert!(String::from_utf8_lossy(&child.stdout).contains("1 passed"));
        return;
    }
    assert!(HttpAdapter::from_env(catalog.resolve("deepseek/deepseek-flash").unwrap()).is_ok());
    assert!(matches!(
        HttpAdapter::from_env(model),
        Err(crate::ai::CallError::Authentication)
    ));
    for replacement in [oauth(), key("FAKE_ENDPOINT")] {
        declare(&mut data, MODEL, replacement);
        let updated = trusted(&data.to_string()).unwrap();
        let changed = updated.resolve(id).unwrap();
        assert_ne!(model, changed);
        assert_eq!(
            HttpAdapter::from_env(changed).is_ok(),
            matches!(changed.authentication(), Authentication::ApiKey { .. })
        );
    }
}
