use loushang::{
    ai::{Authentication, CatalogError, CatalogLayers, Declaration::*, ModelSource},
    apphost::catalog::{BatchLimits, Rejection, ReloadError, reload},
    foundation::json::{Error, Limits},
};

const LAB: &str = include_str!("../data/lab.json");
const ID: &str = "deepseek:openai-completions:deepseek-v4-pro";

fn limits() -> BatchLimits {
    BatchLimits {
        document: Limits::default(),
        documents: 4,
        bytes: 4096,
    }
}

#[test]
fn fallback_chain_tracks_exact_identity_and_rebuilds_whole_models() {
    let mut active = CatalogLayers::default().build_with_origins().unwrap();
    let old = active.catalog().clone();
    let id = ID.parse().unwrap();
    let extra = LAB.replace("writer", "editor");
    let user = LAB.replace("lab:west:writer", ID).replace(
        r#""displayName":"#,
        r#""defaults":{"maxTokens":123},"displayName":"#,
    );
    let project = LAB
        .replace("lab:west:writer", ID)
        .replace("inference.", "project.");
    let both = CatalogLayers {
        user: &[&extra, &user],
        project: &[&project],
    };
    reload(&mut active, &both, limits()).unwrap();
    assert!(active.catalog().models().eq(both.build().unwrap().models()));
    assert_eq!(active.origins(&id), &[Project(0), User(1), Builtin]);
    let selected = active.catalog().get(&id).unwrap().clone();
    assert_eq!(selected.source(), ModelSource::Project);
    assert_eq!(selected.defaults().max_output_tokens, None);
    assert_eq!(selected.authentication(), &Authentication::Explicit);
    assert_eq!(selected.base_url(), "https://project.example.org/v1");
    let other = "lab:west:editor".parse().unwrap();
    assert_eq!(active.origins(&other), &[User(0)]);
    for sibling in old.models().filter(|m| m.id() != &id) {
        assert_eq!(active.catalog().get(sibling.id()).unwrap(), sibling);
    }

    let personal = CatalogLayers {
        user: both.user,
        project: &[],
    };
    reload(&mut active, &personal, limits()).unwrap();
    assert_eq!(active.origins(&id), &[User(1), Builtin]);
    let next = active.catalog().get(&id).unwrap();
    assert_eq!(next.source(), ModelSource::User);
    assert_eq!(next.defaults().max_output_tokens, Some(123));
    assert_eq!(next.base_url(), "https://inference.example.org/v1");
    assert_eq!(selected.base_url(), "https://project.example.org/v1");
    reload(&mut active, &CatalogLayers::default(), limits()).unwrap();
    assert_eq!(active.origins(&id), &[Builtin]);
    assert!(active.catalog().models().eq(old.models()));
    assert!(active.origins(&other).is_empty());
}

#[test]
fn rejected_batches_leave_both_catalog_and_explanation_unchanged() {
    let first = LAB.replace("writer", "DONT_ECHO");
    let other = LAB.replace("writer", "other");
    let conflict = other.replace("inference.", "new.");
    let bad = first.replacen('{', "{\n  \"version\": 5,", 1);
    let initial = CatalogLayers {
        user: &[&first],
        project: &[&first],
    };
    let mut active = initial.build_with_origins().unwrap();
    let old = active.catalog().clone();
    let id = "lab:west:DONT_ECHO".parse().unwrap();
    for (user, project, at, reason) in [
        (
            vec![&bad],
            vec![&first],
            User(0),
            Rejection::Format {
                line: 2,
                column: 11,
            },
        ),
        (
            vec![&first],
            vec![&other, &bad],
            Project(1),
            Rejection::Format {
                line: 2,
                column: 11,
            },
        ),
        (vec![&first, &first], vec![], User(1), Rejection::Duplicate),
        (
            vec![],
            vec![&first, &conflict],
            Project(1),
            Rejection::EndpointConflict,
        ),
    ] {
        let user: Vec<_> = user.into_iter().map(String::as_str).collect();
        let project: Vec<_> = project.into_iter().map(String::as_str).collect();
        let layers = CatalogLayers {
            user: &user,
            project: &project,
        };
        let err = reload(&mut active, &layers, limits()).unwrap_err();
        assert_eq!(err, ReloadError::Document { at, reason });
        assert!(!format!("{err:?} {err}").contains("DONT_ECHO"));
        let sdk = layers.build_with_origins().err().unwrap();
        assert_eq!(sdk.at, at);
        assert_eq!(sdk.error, layers.build().unwrap_err());
        assert!(!format!("{sdk:?} {sdk}").contains("DONT_ECHO"));
        assert!(active.catalog().models().eq(old.models()));
        assert_eq!(active.origins(&id), &[Project(0), User(0)]);
        assert_eq!(
            active.catalog().resolve("lab/other").unwrap_err(),
            CatalogError::NotFound
        );
    }
    reload(
        &mut active,
        &CatalogLayers {
            user: &[&first],
            project: &[],
        },
        limits(),
    )
    .unwrap();
    assert_eq!(active.origins(&id), &[User(0)]);
}

#[test]
fn capacity_is_checked_before_parsing_and_no_file_can_bypass_it() {
    let layers = CatalogLayers {
        user: &[LAB],
        project: &[LAB],
    };
    let mut active = CatalogLayers::default().build_with_origins().unwrap();
    let exact = BatchLimits {
        documents: 2,
        bytes: 2 * LAB.len(),
        document: Limits {
            bytes: LAB.len(),
            depth: 6,
            values: 19,
        },
    };
    let low = Limits {
        values: 18,
        ..exact.document
    };
    for (changed, expected) in [
        (
            BatchLimits {
                documents: 1,
                ..exact
            },
            ReloadError::Documents(Project(0)),
        ),
        (
            BatchLimits {
                bytes: exact.bytes - 1,
                ..exact
            },
            ReloadError::Bytes(Project(0)),
        ),
        (
            BatchLimits {
                document: low,
                ..exact
            },
            ReloadError::Document {
                at: User(0),
                reason: Rejection::Limit {
                    reason: Error::Values,
                    line: 10,
                    column: 54,
                },
            },
        ),
    ] {
        assert_eq!(reload(&mut active, &layers, changed), Err(expected));
        assert_eq!(active.catalog().models().len(), 44);
    }
    reload(&mut active, &layers, exact).unwrap();
    let id = "lab:west:writer".parse().unwrap();
    assert_eq!(active.origins(&id), &[Project(0), User(0)]);
    let invalid = BatchLimits {
        document: Limits {
            bytes: 0,
            ..exact.document
        },
        ..exact
    };
    assert_eq!(
        reload(&mut active, &CatalogLayers::default(), invalid),
        Err(ReloadError::InvalidLimits)
    );
    assert_eq!(active.origins(&id), &[Project(0), User(0)]);
}

#[test]
fn equal_routes_do_not_imply_equal_fallbacks() {
    let mut snapshot = CatalogLayers {
        user: &[LAB],
        project: &[LAB],
    }
    .build_with_origins()
    .unwrap();
    let current = snapshot.catalog().clone();
    let key = current.resolve("lab/writer").unwrap().id();
    assert_eq!(snapshot.origins(key), &[Project(0), User(0)]);
    reload(
        &mut snapshot,
        &CatalogLayers {
            user: &[],
            project: &[LAB],
        },
        limits(),
    )
    .unwrap();
    assert!(snapshot.catalog().models().eq(current.models()));
    assert_eq!(snapshot.origins(key), &[Project(0)]);
    reload(&mut snapshot, &CatalogLayers::default(), limits()).unwrap();
    assert_eq!(
        snapshot.catalog().get(key).unwrap_err(),
        CatalogError::NotFound
    );
    assert!(snapshot.origins(key).is_empty());
}

#[test]
fn later_capacity_failure_precedes_earlier_content_error_without_publication() {
    let mut active = CatalogLayers {
        user: &[LAB],
        project: &[LAB],
    }
    .build_with_origins()
    .unwrap();
    let saved = active.catalog().clone();
    let id = saved.resolve("lab/writer").unwrap().id();
    for bad in [r#"{"bindings":[]}"#, r#"{"version":5}"#] {
        let layers = CatalogLayers {
            user: &[bad],
            project: &[LAB],
        };
        let total = bad.len() + LAB.len();
        let limits = BatchLimits {
            bytes: total - 1,
            ..limits()
        };
        assert_eq!(
            reload(&mut active, &layers, limits),
            Err(ReloadError::Bytes(Project(0)))
        );
        assert!(active.catalog().models().eq(saved.models()));
        assert_eq!(active.origins(id), &[Project(0), User(0)]);
        let enough = BatchLimits {
            bytes: total,
            ..limits
        };
        assert!(matches!(
            reload(&mut active, &layers, enough),
            Err(ReloadError::Document { at: User(0), .. })
        ));
        assert!(active.catalog().models().eq(saved.models()));
        assert_eq!(active.origins(id), &[Project(0), User(0)]);
    }
}
