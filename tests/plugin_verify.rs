use loushang::{
    foundation::json::Error as JsonError,
    harness::plugins::{
        author::{Pin, Reason, verify},
        manifest::{Candidate, Error},
        resources::Package,
    },
};

const REVIEW: &[u8] = include_bytes!("../data/resources/review.bundle");

fn stored_pin() -> Pin {
    Pin {
        id: "review".into(),
        release: 2,
        sha256: "635c7e2ef730f00b5be2a08379d2f55849201b08ae150b5e600bb30db8762d0f".into(),
    }
}

#[test]
fn reopen_selected_revision() {
    let mut incoming = REVIEW.to_vec();
    let snapshot = verify(&incoming, Some(&stored_pin())).unwrap();
    let mut pin = stored_pin();
    pin.release += 1;
    let Err(err) = verify(REVIEW, Some(&pin)) else {
        panic!("accepted wrong release")
    };
    assert_eq!(
        (err.at.as_str(), err.reason),
        ("manifest.release", Reason::Version)
    );
    pin.id = "another".into();
    let Err(err) = verify(REVIEW, Some(&pin)) else {
        panic!("accepted wrong name")
    };
    assert_eq!(
        (err.at.as_str(), err.reason),
        ("manifest.id", Reason::Conflict)
    );
    incoming.push(b' ');
    assert_eq!(snapshot.bytes(), REVIEW);
    assert_eq!(snapshot.manifest().capabilities[0].id, "books.lookup");
    assert_eq!(snapshot.pin().sha256, stored_pin().sha256);
    assert!(verify(&incoming, None).is_ok());
    let Err(err) = verify(&incoming, Some(&stored_pin())) else {
        panic!("accepted another revision")
    };
    assert_eq!(
        (err.at.as_str(), err.reason),
        ("pin.sha256", Reason::Digest)
    );
    assert!(verify(REVIEW, Some(&stored_pin())).is_ok());
}

#[test]
fn distinct_format_has_no_legacy_fallback() {
    // D49 旧入口最小反例与封卷示例分别对照，不能用笼统的 is_err 掩盖回退。
    let desk=br#"{"bundle_version":1,"engine_api":1,"manifest":{"id":"desk","release":1,"capabilities":[{"id":"desk.look","abi":1,"implementation":"view"}],"implementations":[{"id":"view","operation":"read"}],"resources":[{"name":"policy","kind":"skill","description":"guide"}],"dependencies":[],"permissions":["read"]},"files":[{"name":"policy","sha256":"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad","text":"abc"}]}"#;
    for bytes in [desk.as_slice(), REVIEW] {
        assert!(verify(bytes, None).is_ok());
        assert!(matches!(
            Candidate::builtin("source", bytes),
            Err(Error::Json(JsonError::Depth))
        ));
        assert!(matches!(
            Package::builtin("source", bytes),
            Err(Error::Json(JsonError::Depth))
        ));
    }
}

fn rejects(raw: &[u8], at: &str, reason: Reason) {
    let Err(e) = verify(raw, None) else {
        panic!("invalid bundle accepted")
    };
    assert_eq!(e.at, at);
    assert_eq!(e.reason, reason);
    assert!(!format!("{e:?} {e}").contains("secret"));
}

#[test]
fn no_positional_records_or_hidden_instructions() {
    for (raw, at) in [
        (r#"[]"#, "$"),
        (r#"{"manifest":[]}"#, "manifest"),
        (r#"{"files":[{},[]]}"#, "files[1]"),
        (
            r#"{"manifest":{"dependencies":[["secret",1]]}}"#,
            "manifest.dependencies[0]",
        ),
        (
            r#"{"manifest":{"capabilities":{}}}"#,
            "manifest.capabilities",
        ),
    ] {
        rejects(raw.as_bytes(), at, Reason::Shape);
    }
    let Err(e) = verify(b"{\n\"secret\":true}", None) else {
        panic!("unknown field accepted")
    };
    assert_eq!(e.reason, Reason::Shape);
    assert!(e.at.starts_with("2:"));
    assert!(!format!("{e} {e:?}").contains("secret"));
    rejects(
        br#"{"secret":1,"secr\u0065t":2}"#,
        "$",
        Reason::Json(JsonError::DuplicateKey),
    );
}

#[test]
fn enforce_closed_declarations_on_receipt() {
    use Reason::*;
    for (from, to, at, reason) in [
        (
            r#""bundle_version":1"#,
            r#""bundle_version":2"#,
            "bundle_version",
            Version,
        ),
        (
            r#""engine_api":1"#,
            r#""engine_api":2"#,
            "engine_api",
            Version,
        ),
        ("review", "../secret", "manifest.id", Shape),
        ("citation", "../secret", "manifest.resources[0].name", Shape),
        (
            r#""release":2"#,
            r#""release":0"#,
            "manifest.release",
            Version,
        ),
        (
            "books.lookup",
            "secret",
            "manifest.capabilities[0].id",
            Shape,
        ),
        (
            r#""abi":1"#,
            r#""abi":2"#,
            "manifest.capabilities[0].abi",
            Version,
        ),
        (
            "open_note",
            "secret",
            "manifest.capabilities[0].implementation",
            Missing,
        ),
        (
            "library.index",
            "books.lookup",
            "manifest.dependencies[0].id",
            Conflict,
        ),
        (
            r#""implementations":["#,
            r#""implementations":[{"id":"secret","operation":"read"},"#,
            "manifest.implementations[0].id",
            Undeclared,
        ),
        (
            r#""operation":"read""#,
            r#""operation":"secret""#,
            "manifest.implementations[0].operation",
            Missing,
        ),
        (
            r#""permissions":["read"]"#,
            r#""permissions":["read","secret"]"#,
            "manifest.permissions[1]",
            Undeclared,
        ),
        (
            r#""permissions":["read"]"#,
            r#""permissions":["read","read"]"#,
            "manifest.permissions[1]",
            Conflict,
        ),
        (
            "prompt",
            "secret",
            "manifest.resources[0].kind",
            Unsupported,
        ),
        (
            "核对来源",
            r#"secret\n"#,
            "manifest.resources[0].description",
            Shape,
        ),
        (
            r#""files":["#,
            r#""files":[{"name":"secret","text":"x","sha256":"z"},"#,
            "files[0].name",
            Undeclared,
        ),
        ("aced5a74", "eced5a74", "files[0].sha256", Digest),
        ("按页码列出原文出处。", "secret", "files[0].sha256", Digest),
    ] {
        let original = std::str::from_utf8(REVIEW).unwrap();
        let raw = original.replacen(from, to, 1);
        assert_ne!(raw, original);
        rejects(raw.as_bytes(), at, reason);
    }
}

#[test]
fn limits_apply_before_accepting_an_incomplete_or_oversized_package() {
    let raw = std::str::from_utf8(REVIEW).unwrap();
    let (manifest, _) = raw.split_once(r#""files":["#).unwrap();
    rejects(
        format!("{manifest}\"files\":[]}}").as_bytes(),
        "manifest.resources[0].name",
        Reason::Missing,
    );
    let many = raw.replace(
        r#""permissions":["read"]"#,
        &format!(r#""permissions":[{}"read"]"#, r#""read","#.repeat(32)),
    );
    rejects(many.as_bytes(), "manifest.permissions", Reason::Limit);
    let empty=br#"{"bundle_version":1,"engine_api":1,"manifest":{"id":"empty","release":1,"capabilities":[],"implementations":[],"resources":[],"dependencies":[],"permissions":[]},"files":[]}"#;
    rejects(empty, "manifest", Reason::Missing);
    let mut exact = REVIEW.to_vec();
    exact.resize(65536, b' ');
    assert_eq!(verify(&exact, None).unwrap().bytes(), exact);
    exact.push(b' ');
    rejects(&exact, "$", Reason::Json(JsonError::Bytes));
    rejects(b"[[[[[[]]]]]]", "$", Reason::Json(JsonError::Depth));
    rejects(
        format!("[{}0]", "0,".repeat(1024)).as_bytes(),
        "$",
        Reason::Json(JsonError::Values),
    );
}

#[test]
fn decoded_text_obeys_resource_rules() {
    let raw = std::str::from_utf8(REVIEW).unwrap();
    let body = |value: &str| raw.replace("按页码列出原文出处。", value);
    for value in ["  ", r#"secret\r"#, r#"secret\u202E"#, r#"secret\u0000"#] {
        rejects(body(value).as_bytes(), "files[0].text", Reason::Shape);
    }
    let boundary = "界".repeat(10922) + "ab";
    rejects(
        body(&format!("{boundary}c")).as_bytes(),
        "files[0].text",
        Reason::Limit,
    );
    for (encoded, hash) in [
        (
            r#"页\n\t核"#,
            "12d43d8c38dbc8d1a5c1e4ecfec271a6267f1a3a5505b8f7127127eb84751bea",
        ),
        (
            &*boundary,
            "c5b285d8c5895d0570ae56e45b56bf208d3e1a58512e44314e1ef05a22016006",
        ),
    ] {
        let updated = body(encoded).replace(
            "aced5a747b8b6daf9e31ac87845114704a96ad45e74f1541fa237dc6036a8d93",
            hash,
        );
        assert!(verify(updated.as_bytes(), None).is_ok());
    }
}
