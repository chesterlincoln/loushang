use loushang::foundation::json;
use loushang::harness::plugins::{
    Registry,
    author::{
        Capability, Error, Implementation, Manifest, Reason, Requirement, Resource, pack, verify,
    },
    manifest::Candidate,
    resources::Package,
};
use std::error::Error as StdError;

type Result = std::result::Result<(), Box<dyn StdError>>;
fn desk() -> Manifest {
    Manifest {
        id: "desk".into(),
        release: 4,
        capabilities: vec![Capability {
            id: "notes.lookup".into(),
            abi: 1,
            implementation: "view".into(),
        }],
        implementations: vec![Implementation {
            id: "view".into(),
            operation: "read".into(),
        }],
        resources: vec![Resource {
            name: "policy".into(),
            kind: "skill".into(),
            description: "guide".into(),
        }],
        dependencies: vec![Requirement {
            id: "books.index".into(),
            abi: 1,
        }],
        permissions: vec!["read".into()],
    }
}
fn reject<T>(result: std::result::Result<T, Error>, at: &str, reason: Reason) {
    let Err(error) = result else {
        panic!("accepted invalid declaration")
    };
    assert_eq!(error.at, at);
    assert_eq!(error.reason, reason);
    assert!(!format!("{error:?} {error}").contains("secret"));
}

#[test]
fn frozen_bundle() -> Result {
    let host = Registry::new(&["read"])?;
    let mut author = "abc".to_owned();
    let built = pack(desk(), &[("policy", &author)])?;
    author.clear();
    let pin = built.pin();
    assert_eq!((&*pin.id, pin.release, pin.sha256.len()), ("desk", 4, 64));
    let raw = built.bytes().to_vec();
    assert_eq!(raw, pack(desk(), &[("policy", "abc")])?.bytes());
    assert!(
        std::str::from_utf8(&raw)?
            .contains("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    let restored = verify(&raw, Some(pin))?;
    assert_eq!(restored.manifest().permissions, ["read"]);
    assert_eq!(restored.manifest().dependencies[0].id, "books.index");
    assert_eq!(restored.manifest().capabilities[0].id, "notes.lookup");
    assert_eq!(restored.manifest().implementations[0].operation, "read");
    assert_eq!(restored.manifest().resources[0].name, "policy");
    assert_eq!(restored.bytes(), raw);
    assert!(Candidate::builtin("desk", &raw).is_err());
    assert!(Package::builtin("desk", &raw).is_err());
    assert!(host.bind("view").is_err());
    assert_eq!(host.active().count(), 0);
    Ok(())
}

#[test]
fn edits_have_safe_positions() -> Result {
    let built = pack(desk(), &[("policy", "abc")])?;
    let raw = std::str::from_utf8(built.bytes())?;
    for (from, to, at, reason) in [
        (
            r#""bundle_version":1"#,
            r#""bundle_version":2"#,
            "bundle_version",
            Reason::Version,
        ),
        (
            r#""engine_api":1"#,
            r#""engine_api":2"#,
            "engine_api",
            Reason::Version,
        ),
        (
            r#""release":4"#,
            r#""release":5"#,
            "manifest.release",
            Reason::Version,
        ),
        (
            r#""abi":1"#,
            r#""abi":3"#,
            "manifest.capabilities[0].abi",
            Reason::Version,
        ),
        ("ba7816bf", "ea7816bf", "files[0].sha256", Reason::Digest),
        (r#""abc""#, r#""xyz""#, "files[0].sha256", Reason::Digest),
        (
            r#""files":["#,
            r#""files":[{"name":"secret","text":"x","sha256":"0"},"#,
            "files[0].name",
            Reason::Undeclared,
        ),
        (
            r#""capabilities":["#,
            r#""capabilities":[["secret",1,"view"],"#,
            "manifest.capabilities[0]",
            Reason::Shape,
        ),
        ("guide", "other", "pin.sha256", Reason::Digest),
        (r#""desk""#, r#""other""#, "manifest.id", Reason::Conflict),
    ] {
        let changed = raw.replacen(from, to, 1);
        assert_ne!(changed, raw);
        reject(verify(changed.as_bytes(), Some(built.pin())), at, reason);
    }
    assert_eq!(
        verify(raw.as_bytes(), Some(built.pin()))?.bytes(),
        built.bytes()
    );
    Ok(())
}

#[test]
fn no_authority_or_hidden_files() -> Result {
    let mut spec = desk();
    spec.permissions.clear();
    reject(
        pack(spec, &[]),
        "manifest.implementations[0].operation",
        Reason::Missing,
    );
    let mut spec = desk();
    spec.permissions.push("secret".into());
    reject(
        pack(spec, &[]),
        "manifest.permissions[1]",
        Reason::Undeclared,
    );
    let mut spec = desk();
    spec.capabilities[0].implementation = "secret".into();
    reject(
        pack(spec, &[]),
        "manifest.capabilities[0].implementation",
        Reason::Missing,
    );
    let mut spec = desk();
    spec.dependencies[0].id = "notes.lookup".into();
    reject(
        pack(spec, &[]),
        "manifest.dependencies[0].id",
        Reason::Conflict,
    );
    let mut spec = desk();
    spec.resources[0].kind = "worker".into();
    reject(
        pack(spec, &[]),
        "manifest.resources[0].kind",
        Reason::Unsupported,
    );
    reject(
        pack(desk(), &[]),
        "manifest.resources[0].name",
        Reason::Missing,
    );
    reject(
        pack(desk(), &[("policy", "abc"), ("policy", "abc")]),
        "files[1].name",
        Reason::Conflict,
    );
    reject(
        pack(desk(), &[("../secret", "abc")]),
        "files[0].name",
        Reason::Shape,
    );
    reject(
        pack(desk(), &[("policy", &"a".repeat(32769))]),
        "files[0].text",
        Reason::Limit,
    );
    Ok(())
}

#[test]
fn bounded_declarations() -> Result {
    for (raw, why) in [
        (
            br#"{"secret":1,"secr\u0065t":1}"#.to_vec(),
            json::Error::DuplicateKey,
        ),
        (vec![b' '; 65537], json::Error::Bytes),
        (b"[[[[[[]]]]]]".to_vec(), json::Error::Depth),
        (
            format!("[{}0]", "1,".repeat(1024)).into_bytes(),
            json::Error::Values,
        ),
        (b"{}secret".to_vec(), json::Error::Syntax),
    ] {
        reject(verify(&raw, None), "$", Reason::Json(why));
    }
    reject(verify(b"[]", None), "$", Reason::Shape);
    let built = pack(desk(), &[("policy", "abc")])?;
    let mut exact = built.bytes().to_vec();
    exact.resize(65536, b' ');
    assert_eq!(verify(&exact, None)?.bytes(), exact);
    reject(
        verify(&exact, Some(built.pin())),
        "pin.sha256",
        Reason::Digest,
    );
    let raw = std::str::from_utf8(built.bytes())?;
    for bad in [
        raw.replace(r#""engine_api":1"#, r#""engine_api":1.0"#),
        raw.replacen('{', r#"{"secret":true,"#, 1),
    ] {
        let Err(e) = verify(bad.as_bytes(), None) else {
            panic!("accepted invalid field")
        };
        assert_eq!(e.reason, Reason::Shape);
        assert!(e.at.starts_with("1:"));
        assert!(!format!("{e} {e:?}").contains("secret"));
    }
    Ok(())
}

#[test]
fn single_family_and_size_edges() -> Result {
    let mut spec = desk();
    spec.capabilities.clear();
    spec.implementations.clear();
    spec.permissions.clear();
    spec.dependencies.clear();
    let only_text = pack(spec, &[("policy", &"u".repeat(32768))])?;
    assert!(
        verify(only_text.bytes(), None)?
            .manifest()
            .capabilities
            .is_empty()
    );
    let mut spec = desk();
    spec.resources.clear();
    let no_files = pack(spec, &[])?;
    assert!(
        verify(no_files.bytes(), None)?
            .manifest()
            .resources
            .is_empty()
    );
    reject(
        pack(desk(), &[("policy", &"\"".repeat(32768))]),
        "$",
        Reason::Limit,
    );
    let mut spec = desk();
    spec.dependencies[0].abi = 2;
    reject(
        pack(spec, &[]),
        "manifest.dependencies[0].abi",
        Reason::Version,
    );
    Ok(())
}

fn collection(dependencies: usize, capabilities: usize) -> Manifest {
    let mut spec = desk();
    spec.dependencies = (0..dependencies)
        .map(|i| Requirement {
            id: format!("books.index{i}"),
            abi: 1,
        })
        .collect();
    spec.capabilities = (0..capabilities)
        .map(|i| Capability {
            id: format!("notes.lookup{i}"),
            abi: 1,
            implementation: "view".into(),
        })
        .collect();
    spec
}

#[test]
fn dependency_and_mixed_item_limits_on_both_paths() -> Result {
    let files = &[("policy", "abc")];
    let exact = pack(collection(16, 31), files)?;
    let received = verify(exact.bytes(), Some(exact.pin()))?;
    assert_eq!(received.manifest().dependencies.len(), 16);
    assert_eq!(received.manifest().capabilities.len(), 31);
    assert_eq!(received.manifest().resources.len(), 1);
    reject(
        pack(collection(17, 31), files),
        "manifest.dependencies",
        Reason::Limit,
    );
    reject(pack(collection(16, 32), files), "manifest", Reason::Limit);

    // 在已封装的合法包里直接增加独立条目。不能借用 pack 的失败代替验证收件方。
    let raw = std::str::from_utf8(exact.bytes())?;
    let extra_dependency = raw.replacen(
        r#""dependencies":["#,
        r#""dependencies":[{"id":"books.extra","abi":1},"#,
        1,
    );
    reject(
        verify(extra_dependency.as_bytes(), None),
        "manifest.dependencies",
        Reason::Limit,
    );
    let extra_capability = raw.replacen(
        r#""capabilities":["#,
        r#""capabilities":[{"id":"notes.extra","abi":1,"implementation":"view"},"#,
        1,
    );
    reject(
        verify(extra_capability.as_bytes(), None),
        "manifest",
        Reason::Limit,
    );
    Ok(())
}

#[test]
fn encoded_limit_counts_escapes_and_recovers() -> Result {
    let first = pack(desk(), &[("policy", "a")])?;
    let room = 65_536 - (first.bytes().len() - 1);
    let mut text = "\"".repeat(room / 2);
    if room % 2 != 0 {
        text.push('x')
    }
    let exact = pack(desk(), &[("policy", &text)])?;
    assert_eq!(exact.bytes().len(), 65_536);
    text.push('z');
    reject(pack(desk(), &[("policy", &text)]), "$", Reason::Limit);
    assert_eq!(
        verify(exact.bytes(), Some(exact.pin()))?.bytes(),
        exact.bytes()
    );
    assert_eq!(first.bytes(), pack(desk(), &[("policy", "a")])?.bytes());
    Ok(())
}

#[test]
fn file_order_and_combined_size() -> Result {
    fn three() -> Manifest {
        let mut spec = desk();
        for name in ["intro", "notes"] {
            spec.resources.push(Resource {
                name: name.into(),
                kind: "prompt".into(),
                description: "brief".into(),
            });
        }
        spec
    }
    let full = "a".repeat(32_768);
    reject(
        pack(
            three(),
            &[("notes", &full), ("intro", &full), ("policy", "a")],
        ),
        "$",
        Reason::Limit,
    );
    let ordered = pack(
        three(),
        &[("notes", "three"), ("intro", "two"), ("policy", "one")],
    )?;
    let raw = std::str::from_utf8(ordered.bytes())?;
    assert!(raw.find("three").ok_or("no notes")? < raw.find("two").ok_or("no intro")?);
    assert!(raw.find("two").ok_or("no intro")? < raw.find("one").ok_or("no policy")?);
    assert_eq!(
        verify(ordered.bytes(), None)?.manifest().resources[0].name,
        "policy"
    );
    Ok(())
}
