// Appended to the isolated edit tests. Pause immediately after reading a.
#[test]
fn copy_only_preserves_a_late_editor_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a");
    fs::write(&path, "one\nuser\n").unwrap();
    let grant = Grant {
        path: "a".into(),
        writable: false,
    };
    let w = Workspace::open_files(dir.path(), vec![grant]).unwrap();
    let c = Cancellation::new();
    let source = w.copy_source("a", &c).unwrap();
    schedule(Step::Sampled, move || fs::write(path, "late").unwrap());
    let copy = w.prepare_copy(&source, &edit(), &c).unwrap();
    assert!(ACTION.take().is_none());
    assert_eq!(source.text(), "one\nuser\n");
    assert_eq!(copy, "two\nuser\n");
    assert_eq!(w.read("a").unwrap(), "late");
    assert_ne!(w.fingerprint().unwrap(), source.fingerprint());
}
