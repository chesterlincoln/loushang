use loushang::ai::{Catalog, CatalogError};

#[test]
fn endpoint_labels_neither_choose_nor_disambiguate_a_route() {
    let catalog = Catalog::builtin().unwrap();
    let Err(CatalogError::Ambiguous(ids)) = catalog.resolve("kimi-code/kimi-for-coding") else {
        panic!("an endpoint must be selected explicitly");
    };
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0].endpoint(), ids[1].endpoint());
    for id in ids {
        let model = catalog.get(&id).unwrap();
        assert_eq!(model.region(), Some("cn"));
        assert_eq!(model.lane(), Some("coding"));
        assert_eq!(model.id(), &id);
    }
    let unlabelled = catalog.resolve("deepseek/deepseek-v4-pro").unwrap();
    assert_eq!((unlabelled.region(), unlabelled.lane()), (None, None));
}

const LAB: &str = include_str!("../data/lab.json");

fn declared(region: &str, lane: &str) -> String {
    let mut doc: serde_json::Value = serde_json::from_str(LAB).unwrap();
    let entry = &mut doc["bindings"][0];
    entry["region"] = region.into();
    entry["lane"] = lane.into();
    doc.to_string()
}

#[test]
fn each_builtin_binding_exposes_exactly_the_declared_endpoint() {
    let source: serde_json::Value =
        serde_json::from_str(include_str!("../data/models.json")).unwrap();
    let catalog = Catalog::builtin().unwrap();
    assert_eq!(catalog.models().len(), 44);
    for m in catalog.models() {
        let e = &source["providers"][m.id().provider()]["endpoints"][m.id().endpoint()];
        assert!(e.is_object());
        assert_eq!(m.region(), e["region"].as_str());
        assert_eq!(m.lane(), e["lane"].as_str());
    }
}

#[test]
fn invalid_declarations_are_rejected_without_echoing_values() {
    for field in ["region", "lane"] {
        for invalid in [
            serde_json::Value::Null,
            false.into(),
            1.into(),
            "".into(),
            " ".into(),
            "private/value".into(),
            "private\n".into(),
            "private:token".into(),
        ] {
            let mut doc: serde_json::Value = serde_json::from_str(LAB).unwrap();
            doc["bindings"][0][field] = invalid;
            let error = Catalog::from_json(&doc.to_string()).unwrap_err();
            assert!(!format!("{error:?} {error}").contains("private"));
        }
    }
}

#[test]
fn labels_are_consistent_within_each_source_only() {
    use loushang::ai::CatalogLayers;
    let first = declared("CN-1", "team_a");
    let base = Catalog::from_json(&first).unwrap();
    let original = base.resolve("lab/writer").unwrap();
    assert_eq!(original.region(), Some("CN-1"));
    assert_eq!(original.lane(), Some("team_a"));
    for next in [
        LAB.to_string(),
        declared("cn-1", "team_a"),
        declared("CN-1", "Team_a"),
    ] {
        let sibling = next.replace("writer", "editor");
        assert_eq!(
            base.with_json(&sibling).unwrap_err(),
            CatalogError::EndpointConflict
        );
        assert_eq!(
            CatalogLayers {
                user: &[&first, &sibling],
                project: &[]
            }
            .build()
            .unwrap_err(),
            CatalogError::EndpointConflict
        );
        let layered = CatalogLayers {
            user: &[&first],
            project: &[&next],
        }
        .build()
        .unwrap();
        let replacement = layered.get(original.id()).unwrap();
        let expected = Catalog::from_json(&next).unwrap();
        let declared = expected.get(original.id()).unwrap();
        assert_eq!(
            (replacement.region(), replacement.lane()),
            (declared.region(), declared.lane())
        );
    }
    let east = declared("eu", "team_b").replace("west", "east");
    assert!(matches!(
        base.with_json(&east).unwrap().resolve("lab/writer"),
        Err(CatalogError::Ambiguous(_))
    ));
}

#[test]
fn metadata_change_invalidates_the_old_adapter_before_io() {
    use loushang::ai::{Adapter, CallError, Context, Generation, HttpAdapter, Request};
    let base = Catalog::from_json(&declared("eu", "team")).unwrap();
    let model = base.resolve("lab/writer").unwrap();
    let adapter = HttpAdapter::api_key(model, "test-only").unwrap();
    for next in [declared("us", "team"), declared("eu", "other")] {
        let current = Catalog::from_json(&next).unwrap();
        assert_eq!(
            adapter.prepare(Request {
                model: current.get(model.id()).unwrap(),
                context: &Context::user("hello"),
                generation: &Generation::default(),
                streaming: false,
                schema: None
            }),
            Err(CallError::Authentication)
        );
    }
}
