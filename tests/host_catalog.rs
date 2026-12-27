use loushang::{
    ai::{Catalog, ModelSource},
    apphost::catalog::{Rejection, extend},
    foundation::json::{Error, Json, Limits},
};

const LAB: &str = include_str!("../data/lab.json");

#[test]
fn full_identity_and_business_numbers_survive() {
    let original = Catalog::builtin().unwrap();
    let json = Json::decode(LAB.as_bytes(), Limits::default()).unwrap();
    let wire = json.encode(Limits::default()).unwrap();
    let next = extend(&original, &wire, Limits::default()).unwrap();
    assert_eq!(next.models().len(), 45);
    for old in original.models() {
        assert_eq!(next.get(old.id()).unwrap(), old);
    }
    let writer = next.resolve("lab:west:writer").unwrap();
    assert_eq!(writer.source(), ModelSource::Explicit);
    assert_eq!(writer.base_url(), "https://inference.example.org/v1");
    assert_eq!(
        writer,
        Catalog::from_json(LAB).unwrap().get(writer.id()).unwrap()
    );

    let price = LAB.replace(
        r#""displayName":"#,
        r#""pricing":{"currency":"CNY","input":0.10000000000000001,"output":0},"displayName":"#,
    );
    assert_eq!(
        Json::decode(price.as_bytes(), Limits::default()),
        Err(Error::Number)
    );
    let declared = extend(&original, &price, Limits::default()).unwrap();
    let route = declared.resolve("lab/writer").unwrap();
    assert_eq!(route.pricing().unwrap().input, 0.1);
}

#[test]
fn original_line_and_byte_column_without_content() {
    let active = Catalog::builtin().unwrap();
    for annotated in [
        r#"  "version"!:99,"#,
        r#"  "bindings":[],"b\u0069ndings"!:[],"#,
        r#"  "bindings":[{"displayName":"中文 DONT_ECHO","defaults":![]}],"#,
        r#"  "bindings":[{"displayName":"中文 DONT_ECHO","d\u0069splayName"!:"x"}],"#,
        r#"  "bindings":[{"defaults":{"maxTokens":2,"maxOutputTokens"!:3}}],"#,
    ] {
        let (before, after) = annotated.split_once('!').unwrap();
        let input = format!("{{\r\n{before}{after}\"bindings\":[]}}");
        let err = extend(&active, &input, Limits::default()).unwrap_err();
        assert_eq!(
            err,
            Rejection::Format {
                line: 2,
                column: before.len()
            }
        );
        assert!(!format!("{err} {err:?}").contains("DONT_ECHO"));
    }
    assert_eq!(
        extend(&active, "\n[[]]", Limits::default()).unwrap_err(),
        Rejection::Format { line: 2, column: 0 }
    );
}

#[test]
fn exact_bounds_ignore_punctuation_inside_strings() {
    let original = Catalog::builtin().unwrap();
    let input = LAB.replace("Writer", r#"中文[{,:}]\",\\\",{}\\"#);
    let budget = Limits {
        bytes: input.len(),
        values: 19,
        depth: 6,
    };
    for (limits, expected) in [
        (budget, None),
        (
            Limits {
                bytes: budget.bytes - 1,
                ..budget
            },
            Some(Error::Bytes),
        ),
        (
            Limits {
                values: budget.values - 1,
                ..budget
            },
            Some(Error::Values),
        ),
        (
            Limits {
                depth: budget.depth - 1,
                ..budget
            },
            Some(Error::Depth),
        ),
        (
            Limits {
                values: 0,
                ..budget
            },
            Some(Error::InvalidLimits),
        ),
    ] {
        assert_eq!(Json::decode(input.as_bytes(), limits).err(), expected);
        let result = extend(&original, &input, limits);
        match expected {
            Some(Error::InvalidLimits) => assert_eq!(result.unwrap_err(), Rejection::InvalidLimits),
            Some(expected) => assert!(
                matches!(result, Err(Rejection::Limit { reason, .. }) if reason == expected)
            ),
            None => {
                result.unwrap();
            }
        }
    }
    let input = "\n {\"中文\": [ {},\n  1 ]}";
    let err = extend(
        &original,
        input,
        Limits {
            values: 3,
            ..Limits::default()
        },
    )
    .unwrap_err();
    assert_eq!(
        err,
        Rejection::Limit {
            reason: Error::Values,
            line: 3,
            column: 2
        }
    );
    let bytes = input.find('中').unwrap() + 1;
    let limits = Limits {
        bytes,
        ..Limits::default()
    };
    assert_eq!(
        extend(&original, input, limits).unwrap_err(),
        Rejection::Limit {
            reason: Error::Bytes,
            line: 2,
            column: 4
        }
    );
}

#[test]
fn content_errors_are_not_reported_as_parser_locations() {
    let original = Catalog::builtin().unwrap();
    let limits = Limits::default();
    let invalid = LAB.replace("8192", "0");
    assert_eq!(
        extend(&original, &invalid, limits).unwrap_err(),
        Rejection::InvalidCatalog
    );
    let active = extend(&original, LAB, limits).unwrap();
    let conflict = LAB
        .replace("writer", "editor")
        .replace("inference.", "new.");
    assert_eq!(
        extend(&active, &conflict, limits).unwrap_err(),
        Rejection::EndpointConflict
    );
}

#[test]
fn late_failure_does_not_change_authority_or_reveal_a_duplicate_id() {
    let prior = Catalog::builtin().unwrap();
    let key = LAB.replace("writer", "DONT_ECHO");
    let mut active = extend(&prior, &key, Limits::default()).unwrap();
    let saved = active.clone();
    let binding = key.split_once('[').unwrap().1.rsplit_once(']').unwrap().0;
    let input = format!(
        r#"{{"bindings":[{},{binding}]}}"#,
        binding.replace("DONT_ECHO", "editor")
    );
    let err = match extend(&active, &input, Limits::default()) {
        Ok(next) => {
            active = next;
            None
        }
        Err(error) => Some(error),
    };
    assert_eq!(err, Some(Rejection::Duplicate));
    assert!(!format!("{} {err:?}", err.unwrap()).contains("DONT_ECHO"));
    assert!(active.models().eq(saved.models()));
    assert!(active.resolve("lab/editor").is_err());
    let next = extend(&active, LAB, Limits::default()).unwrap();
    assert_eq!(next.models().len(), 46);
}

#[test]
fn empty_children_count_once_and_depth_wins_a_tie() {
    let original = Catalog::builtin().unwrap();
    let doc = r#"{"bindings":[{},[]]}"#;
    let exact = Limits {
        bytes: doc.len(),
        depth: 3,
        values: 4,
    };
    // Empty children consume one value each. The typed parser decides their validity.
    assert!(matches!(
        extend(&original, doc, exact),
        Err(Rejection::Format { .. })
    ));
    for (depth, values, reason, column) in [(3, 3, Error::Values, 16), (2, 2, Error::Depth, 13)] {
        assert_eq!(
            extend(
                &original,
                doc,
                Limits {
                    depth,
                    values,
                    ..exact
                }
            )
            .unwrap_err(),
            Rejection::Limit {
                reason,
                line: 1,
                column
            }
        );
    }
}

#[test]
fn diagnostic_distinguishes_configuration_capacity_content_and_conflicts() {
    let active = Catalog::builtin().unwrap();
    let default = Limits::default();
    let text = |input, limits| extend(&active, input, limits).unwrap_err().to_string();
    assert_eq!(
        text(
            LAB,
            Limits {
                depth: 0,
                ..default
            }
        ),
        "目录限额配置无效"
    );
    let unknown = "{\n  \"DONT_ECHO\":true}";
    let message = text(
        unknown,
        Limits {
            values: 1,
            ..default
        },
    );
    assert_eq!(message, "目录超限 JSON Values（行 2，字节列 2）");
    assert_eq!(text(r#"{"bindings":[]}"#, default), "目录声明无效");
    let user = extend(&active, LAB, default).unwrap();
    let changed = LAB
        .replace("writer", "editor")
        .replace("inference.", "DONT_ECHO.");
    assert_eq!(
        extend(&user, &changed, default).unwrap_err().to_string(),
        "端点声明冲突"
    );
}
