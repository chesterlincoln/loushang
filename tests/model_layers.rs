use loushang::ai::{Authentication, Catalog, CatalogError, CatalogLayers, ModelSource};
const LAB: &str = include_str!("../data/lab.json");
const WRITER: &str = "lab:west:writer";

#[test]
fn project_replaces_the_whole_binding_and_removal_restores_the_user_choice() {
    let user = LAB.replace("8192", "16384").replace(
        "\"capabilities\":",
        r#""upstreamId":"custom","defaults":{"maxTokens":321},"capabilities":"#,
    );
    let base = CatalogLayers {
        user: &[&user],
        project: &[],
    };
    let old = base.build().unwrap();
    let original = old.resolve(WRITER).unwrap();
    assert_eq!(original.source(), ModelSource::User);
    assert_eq!(original.defaults().max_output_tokens, Some(321));
    let current = CatalogLayers {
        project: &[LAB],
        ..base
    }
    .build()
    .unwrap();
    let winner = current.get(original.id()).unwrap();
    assert_eq!(winner.source(), ModelSource::Project);
    assert_eq!(winner.authentication(), &Authentication::Explicit);
    assert_eq!(winner.capabilities().context_window, 8192);
    assert_eq!(winner.upstream_id(), "writer");
    assert_eq!(winner.defaults().max_output_tokens, None);
    assert_eq!(
        base.build().unwrap().resolve(WRITER).unwrap().upstream_id(),
        "custom"
    );
    assert_eq!(original.upstream_id(), "custom");
}

#[test]
fn each_layer_must_be_valid_even_if_shadowed() {
    let conflict = LAB
        .replace("writer", "other")
        .replace("inference.", "different.");
    for broken in [&[LAB, LAB][..], &[LAB, &conflict], &[LAB, "{}"]] {
        assert!(
            CatalogLayers {
                user: broken,
                project: &[LAB]
            }
            .build()
            .is_err()
        );
    }
    assert!(matches!(
        CatalogLayers {
            user: &[],
            project: &[LAB, LAB]
        }
        .build(),
        Err(CatalogError::Duplicate(_))
    ));
}

#[test]
fn one_override_leaves_siblings_and_original_credentials_alone() {
    let builtin = CatalogLayers::default().build().unwrap();
    let id = "deepseek:openai-completions:deepseek-v4-pro";
    let json = LAB.replace(WRITER, id);
    let changed = CatalogLayers {
        project: &[&json],
        ..Default::default()
    }
    .build()
    .unwrap();
    assert_eq!(changed.models().len(), builtin.models().len());
    assert_eq!(
        changed.resolve(id).unwrap().authentication(),
        &Authentication::Explicit
    );
    assert_eq!(
        changed.resolve(id).unwrap().base_url(),
        "https://inference.example.org/v1"
    );
    assert!(changed.resolve(id).unwrap().pricing().is_none());
    assert!(builtin.resolve(id).unwrap().is_builtin());
    assert!(
        changed
            .models()
            .filter(|m| m.id().to_string() != id)
            .all(|m| m.source() == ModelSource::Builtin)
    );
    assert_eq!(
        Catalog::from_json(LAB)
            .unwrap()
            .resolve(WRITER)
            .unwrap()
            .source(),
        ModelSource::Explicit
    );
}

#[test]
fn short_names_cannot_choose_between_sources() {
    let east = LAB.replace(":west:", ":east:");
    let c = CatalogLayers {
        user: &[LAB],
        project: &[&east],
    }
    .build()
    .unwrap();
    let Err(CatalogError::Ambiguous(ids)) = c.resolve("lab/writer") else {
        panic!("expected ambiguity")
    };
    assert_eq!(
        ids.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["lab:east:writer", WRITER]
    );
}

#[test]
fn appending_a_new_endpoint_preserves_layered_routes() {
    let id = "deepseek:openai-completions:deepseek-v4-pro";
    let replacement = LAB.replace(WRITER, id);
    let layered = CatalogLayers {
        project: &[&replacement],
        ..Default::default()
    }
    .build()
    .unwrap();
    let more = layered.with_json(LAB).unwrap();
    assert_eq!(more.models().len(), layered.models().len() + 1);
    assert_eq!(
        more.resolve(WRITER).unwrap().source(),
        ModelSource::Explicit
    );
    assert_eq!(more.resolve(id).unwrap().source(), ModelSource::Project);
    assert!(matches!(
        more.with_json(&replacement),
        Err(CatalogError::Duplicate(_))
    ));
    let sibling = LAB.replace(WRITER, "deepseek:openai-completions:another");
    assert_eq!(
        more.with_json(&sibling).unwrap_err(),
        CatalogError::EndpointConflict
    );
    assert!(matches!(
        layered.resolve(WRITER),
        Err(CatalogError::NotFound)
    ));
}

#[test]
fn credentials_are_bound_to_the_effective_model_even_at_the_same_address() {
    use loushang::ai::{Adapter, CallError, Context, Generation, HttpAdapter, Request};
    let load_user = |text: &str| {
        CatalogLayers {
            user: &[text],
            ..Default::default()
        }
        .build()
        .unwrap()
    };
    let user = load_user(LAB);
    let adapter = HttpAdapter::api_key(user.resolve(WRITER).unwrap(), "test-only").unwrap();
    let prepare = |catalog: &Catalog| {
        adapter.prepare(Request {
            model: catalog.resolve(WRITER).unwrap(),
            context: &Context::user("hello"),
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        })
    };
    assert!(prepare(&load_user(LAB)).is_ok());
    let project = CatalogLayers {
        project: &[LAB],
        ..Default::default()
    }
    .build()
    .unwrap();
    for changed in [
        project,
        Catalog::from_json(LAB).unwrap(),
        load_user(&LAB.replace("8192", "4096")),
        load_user(&LAB.replace("Writer", "Writer v2")),
        load_user(&LAB.replace("openai-completions", "openai-responses")),
        load_user(&LAB.replace(
            "\"capabilities\":",
            r#""pricing":{"currency":"USD","input":1,"output":2},"capabilities":"#,
        )),
        load_user(&LAB.replace(
            "\"capabilities\":",
            r#""defaults":{"maxTokens":50},"capabilities":"#,
        )),
        load_user(&LAB.replace("inference.", "new.")),
    ] {
        assert_eq!(prepare(&changed), Err(CallError::Authentication));
    }
}

#[test]
fn a_failed_refresh_never_changes_the_last_good_snapshot() {
    let previous = CatalogLayers {
        user: &[LAB],
        project: &[],
    }
    .build()
    .unwrap();
    for input in ["", "{}", r#"{"bindings":[]}"#] {
        assert!(
            CatalogLayers {
                user: &[LAB],
                project: &[input]
            }
            .build()
            .is_err()
        );
        assert_eq!(
            previous.resolve(WRITER).unwrap().source(),
            ModelSource::User
        );
    }
}

#[test]
fn compatible_siblings_survive_whole_route_replacement() {
    let sibling = LAB.replace(WRITER, "lab:west:editor");
    let moved = LAB.replace("inference.", "project.");
    let result = CatalogLayers {
        user: &[LAB, &sibling],
        project: &[&moved],
    }
    .build()
    .unwrap();
    let editor = result.resolve("lab:west:editor").unwrap();
    assert_eq!(editor.source(), ModelSource::User);
    assert_eq!(editor.base_url(), "https://inference.example.org/v1");
    assert_eq!(
        result.resolve(WRITER).unwrap().base_url(),
        "https://project.example.org/v1"
    );
    let explicit = Catalog::from_json(LAB)
        .unwrap()
        .with_json(&sibling)
        .unwrap();
    assert_eq!(explicit.models().len(), 2);
    assert_eq!(
        result
            .with_json(&LAB.replace(WRITER, "lab:west:extra"))
            .unwrap_err(),
        CatalogError::EndpointConflict
    );
}

#[test]
fn first_invalid_document_wins_and_additions_are_checked_by_id() {
    let duplicate = CatalogError::Duplicate(WRITER.parse().unwrap());
    assert_eq!(
        CatalogLayers {
            user: &[LAB, LAB, "{}"],
            project: &[]
        }
        .build()
        .unwrap_err(),
        duplicate
    );
    let layered = CatalogLayers {
        user: &[LAB],
        project: &[],
    }
    .build()
    .unwrap();
    let item = serde_json::from_str::<serde_json::Value>(LAB).unwrap()["bindings"][0].clone();
    for (name, expected) in [
        ("lab:west:aaa", CatalogError::EndpointConflict),
        ("lab:west:zzz", duplicate),
    ] {
        let mut other = item.clone();
        other["id"] = name.into();
        for records in [[&item, &other], [&other, &item]] {
            let batch = serde_json::json!({"bindings": records});
            assert_eq!(layered.with_json(&batch.to_string()).unwrap_err(), expected);
        }
    }
}
