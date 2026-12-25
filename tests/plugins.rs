use loushang::harness::plugins::*;
const SAMPLE: &str = include_str!("../data/inspect.json");
#[test]
fn no_implicit_grants_or_stale_handles() {
    let mut r = Registry::new(&["read"]).unwrap();
    let rev = r.install(SAMPLE).unwrap();
    assert_eq!(r.enable(&rev, &[]), Err(Error::Denied));
    assert!(r.bind("inspect_source").is_err());
    r.enable(&rev, &["read"]).unwrap();
    let h = r.bind("inspect_source").unwrap();
    assert_eq!(r.resolve(&h), Ok("read"));
    let mut other = Registry::new(&["read"]).unwrap();
    let second = other.install(SAMPLE).unwrap();
    other.enable(&second, &["read"]).unwrap();
    assert_eq!(other.resolve(&h), Err(Error::Stale));
    r.disable(&rev).unwrap();
    r.enable(&rev, &["read"]).unwrap();
    assert_eq!(r.resolve(&h), Err(Error::Stale));
}
#[test]
fn registration_is_atomic_and_respects_dependency_order() {
    let mut r = Registry::new(&["read"]).unwrap();
    let dep=r.install(r#"{"version":1,"id":"plus","dependencies":["inspector"],"capabilities":[{"name":"extra","description":"extra","operation":"read"}]}"#).unwrap();
    assert_eq!(r.enable(&dep, &["read"]), Err(Error::Dependency));
    let base = r.install(SAMPLE).unwrap();
    r.enable(&base, &["read"]).unwrap();
    r.enable(&dep, &["read"]).unwrap();
    assert_eq!(r.disable(&base), Err(Error::Dependency));
    let conflict=r.install(r#"{"version":1,"id":"other","capabilities":[{"name":"first","description":"first","operation":"read"},{"name":"extra","description":"conflict","operation":"read"}]}"#).unwrap();
    assert_eq!(r.enable(&conflict, &["read"]), Err(Error::Conflict));
    assert!(r.bind("first").is_err());
    r.disable(&dep).unwrap();
    r.disable(&base).unwrap();
}
#[test]
fn updates_require_an_explicit_new_revision() {
    let mut r = Registry::new(&["read"]).unwrap();
    let rev = r.install(SAMPLE).unwrap();
    r.remove(&rev).unwrap();
    let new = r
        .install(&SAMPLE.replace("inspect_source", "view"))
        .unwrap();
    assert_ne!(new.digest, rev.digest);
    assert_eq!(r.enable(&rev, &["read"]), Err(Error::Stale));
    assert!(
        r.install(&SAMPLE.replace("\"read\"", "\"command\""))
            .is_err()
    );
}

#[test]
fn reject_malformed_oversize_and_spoofed_descriptions() {
    let mut r = Registry::new(&["read"]).unwrap();
    for bad in [
        SAMPLE.replace("1,", "2,"),
        SAMPLE.replace("1,", "1,\"exec\":\"other\","),
        SAMPLE.replace("查看", "\u{202e}"),
        SAMPLE.replace("查看", &"x".repeat(513)),
        " ".repeat(65537),
        SAMPLE.replace("查看", "\\u001b"),
    ] {
        assert_eq!(r.install(&bad), Err(Error::Invalid));
    }
    let rev = r
        .install(&SAMPLE.replace("inspect_source", "read"))
        .unwrap();
    assert_eq!(r.enable(&rev, &["read"]), Err(Error::Conflict));
}
#[test]
fn only_explicit_regular_files_and_scoped_grants() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("plugin.json");
    std::fs::write(&path, SAMPLE).unwrap();
    let mut r = Registry::new(&["read", "write"]).unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(r.install_file(link).is_err());
    let rev = r.install_file(&path).unwrap();
    assert_eq!(r.enable(&rev, &["read", "write"]), Err(Error::Denied));
    r.enable(&rev, &["read"]).unwrap();
    assert_eq!(r.remove(&rev), Err(Error::Conflict));
    let h = r.bind("inspect_source").unwrap();
    std::fs::write(&path, SAMPLE.replace("inspect_source", "second")).unwrap();
    assert_eq!(r.resolve(&h), Ok("read"));
    assert_eq!(r.active().count(), 1);
    r.disable(&rev).unwrap();
    assert_eq!(r.active().count(), 0);
    r.remove(&rev).unwrap();
    let next = r.install_file(&path).unwrap();
    assert_ne!(rev, next);
    assert_eq!(r.enable(&rev, &["read"]), Err(Error::Stale));
    assert!(r.bind("second").is_err());
    std::fs::write(path, " ".repeat(65537)).unwrap();
    assert_eq!(
        r.install_file(dir.path().join("plugin.json")),
        Err(Error::Invalid)
    );
}
#[test]
fn cycles_never_activate() {
    let mut r = Registry::new(&["read"]).unwrap();
    for (id, other) in [("a", "b"), ("b", "a")] {
        let m = SAMPLE.replace("inspector", id).replace(
            "\"version\"",
            &format!("\"dependencies\":[\"{other}\"],\"version\""),
        );
        let rev = r.install(&m).unwrap();
        assert_eq!(r.dependencies(&rev).unwrap(), [other]);
        assert_eq!(r.enable(&rev, &["read"]), Err(Error::Dependency));
    }
    assert_eq!(r.active().count(), 0);
}
