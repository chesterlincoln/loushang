use super::{default_tests::fixture, trusted};
use serde_json::{Value, json};

#[test]
fn invalid_properties_do_not_silently_get_a_working_binding() {
    let mut accepted = Vec::new();
    for (path, name, value) in [
        ("", "auth", json!("not a root field")),
        ("/providers/fictional", "autH", json!({})),
        (
            "/providers/fictional/endpoints/west",
            "baseUrlEnv",
            json!("9BAD"),
        ),
        (
            "/providers/fictional/endpoints/west",
            "headers",
            json!({"originator":"bad\nvalue"}),
        ),
        (
            "/providers/fictional/endpoints/west",
            "prefered",
            json!(true),
        ),
        (
            "/providers/fictional/endpoints/west/models/second",
            "upsteamId",
            json!("wrong"),
        ),
        (
            "/providers/fictional/endpoints/west/models/second/capabilities",
            "input",
            json!(["text", "text"]),
        ),
    ] {
        let mut data = fixture();
        data.pointer_mut(path).unwrap()[name] = value;
        match trusted(&data.to_string()) {
            Ok(_) => accepted.push(name),
            Err(err) if matches!(name, "auth" | "autH" | "prefered" | "upsteamId") => assert!(
                matches!(err,crate::ai::CatalogError::InvalidData{line:1,column} if column>0)
            ),
            Err(err) => assert_eq!(err, crate::ai::CatalogError::InvalidCatalog),
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}
#[test]
fn descriptions_are_validated_but_never_authorize_or_select_a_route() {
    use crate::ai::CatalogError;
    let original = trusted(&fixture().to_string()).unwrap();
    let mut data = fixture();
    let provider = &mut data["providers"]["fictional"];
    provider["displayName"] = json!("Example provider");
    provider["website"] = json!("https://example.org");
    let endpoint = &mut provider["endpoints"]["west"];
    endpoint["displayName"] = json!("Example route");
    endpoint["docs"] = json!("https://example.org/docs");
    endpoint["preferred"] = json!(true);
    let first = &mut endpoint["models"]["first"];
    for key in ["family", "alias", "lastUpdated", "knowledge"] {
        first[key] = json!("example");
    }
    let changed = trusted(&data.to_string()).unwrap();
    assert!(original.models().eq(changed.models()));
    assert_eq!(
        changed.resolve("fictional/example").unwrap_err(),
        CatalogError::NotFound
    );
    for (path, key, value) in [
        ("/providers/fictional", "displayName", json!(" ")),
        ("/providers/fictional", "website", json!(false)),
        (
            "/providers/fictional/endpoints/west",
            "displayName",
            Value::Null,
        ),
        (
            "/providers/fictional/endpoints/west",
            "preferred",
            json!("true"),
        ),
        (
            "/providers/fictional/endpoints/west",
            "docs",
            json!("DO_NOT_ECHO\n"),
        ),
        (
            "/providers/fictional/endpoints/west/models/first",
            "family",
            Value::Null,
        ),
        (
            "/providers/fictional/endpoints/west/models/first",
            "alias",
            json!([]),
        ),
        (
            "/providers/fictional/endpoints/west/models/first",
            "knowledge",
            json!(123),
        ),
        (
            "/providers/fictional/endpoints/west/models/first",
            "lastUpdated",
            json!({}),
        ),
    ] {
        let mut bad = data.clone();
        bad.pointer_mut(path).unwrap()[key] = value;
        let error = trusted(&bad.to_string()).unwrap_err();
        assert!(matches!(error, CatalogError::InvalidData { .. }));
        assert!(!format!("{error} {error:?}").contains("DO_NOT_ECHO"));
    }
    let duplicate = data.to_string().replace(
        "\"preferred\":true",
        "\"preferred\":false,\"preferred\":true",
    );
    assert_ne!(duplicate, data.to_string());
    assert!(matches!(
        trusted(&duplicate),
        Err(CatalogError::InvalidData { .. })
    ));
}

#[test]
fn invalid_headers_env_names_and_empty_branches_are_rejected_even_with_valid_siblings() {
    let mut data = fixture();
    let base = data["providers"]["fictional"]["endpoints"]["west"].clone();
    let mut empty = base.clone();
    empty["models"] = json!({});
    data["providers"]["fictional"]["endpoints"]["extra"] = empty;
    assert!(trusted(&data.to_string()).is_err());
    let mut data = fixture();
    data["providers"]["empty"] = json!({"endpoints":{}});
    assert!(trusted(&data.to_string()).is_err());
    for value in ["", " spaced", "tail ", "\n", "a\u{7f}", "a\tvalue", "中文"] {
        let mut data = fixture();
        data["providers"]["fictional"]["endpoints"]["west"]["headers"] =
            json!({"originator":value});
        assert!(trusted(&data.to_string()).is_err(), "{value:?}");
    }
    for value in [
        json!(""),
        json!("A-B"),
        json!("1BAD"),
        json!("not.valid"),
        Value::Null,
    ] {
        let mut data = fixture();
        data["providers"]["fictional"]["endpoints"]["west"]["baseUrlEnv"] = value;
        assert!(trusted(&data.to_string()).is_err());
    }
    let mut data = fixture();
    let endpoint = &mut data["providers"]["fictional"]["endpoints"]["west"];
    endpoint["adapter"] = json!({"strictSchema":"bad"});
    for model in endpoint["models"].as_object_mut().unwrap().values_mut() {
        model["adapter"] = json!({"strictSchema":true});
    }
    assert!(trusted(&data.to_string()).is_err());
}

#[test]
fn env_names_and_static_values_are_checked_offline() {
    let mut data = fixture();
    let endpoint = &mut data["providers"]["fictional"]["endpoints"]["west"];
    endpoint["baseUrlEnv"] = json!("_LAB_1");
    endpoint["headers"] = json!({"originator":"example app"});
    assert_eq!(trusted(&data.to_string()).unwrap().models().len(), 2);
}

#[test]
fn descriptive_unicode_does_not_change_route_and_invalid_labels_have_a_location() {
    use super::CatalogError;
    let mut data = fixture();
    let provider = &mut data["providers"]["fictional"];
    provider["displayName"] = json!("示例模型服务 ☁");
    provider["endpoints"]["west"]["models"]["first"]["family"] = json!("协作");
    let original = trusted(&fixture().to_string()).unwrap();
    assert!(
        trusted(&data.to_string())
            .unwrap()
            .models()
            .eq(original.models())
    );
    for key in ["region", "lane"] {
        for value in [
            Value::Null,
            json!(""),
            json!("space here"),
            json!("东"),
            json!("DO_NOT_ECHO\n"),
        ] {
            let mut invalid = data.clone();
            invalid["providers"]["fictional"]["endpoints"]["west"][key] = value;
            let text = serde_json::to_string_pretty(&invalid).unwrap();
            let row = text
                .lines()
                .position(|line| line.contains(&format!("\"{key}\":")))
                .unwrap()
                + 1;
            let err = trusted(&text).unwrap_err();
            assert!(matches!(err,CatalogError::InvalidData{line,column} if line==row && column>0));
            assert!(!format!("{err:?} {err}").contains("DO_NOT_ECHO"));
        }
    }
}
