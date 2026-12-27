//! 首条与队列共用一次容量准入。单用户独立核对两条进度。
use loushang::harness::{
    Binding, Error, Session, SessionDirectory, inputs::create_first_with_inputs,
};
use std::{fs, os::unix::fs::PermissionsExt};
fn fixture() -> (tempfile::TempDir, SessionDirectory, Binding) {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let directory = SessionDirectory::scan(root.path()).unwrap();
    let binding = Binding {
        session: "job".into(),
        product: "stock".into(),
        workspace: "here".into(),
        model: "offline".into(),
    };
    (root, directory, binding)
}

#[test]
fn three_names_or_none() {
    let (root, directory, binding) = fixture();
    for n in 0..4094 {
        fs::write(root.path().join(n.to_string()), []).unwrap();
    }
    let create = || create_first_with_inputs(&directory, &binding, "o", "问", |_| true, |_| Ok(()));
    assert!(matches!(create(), Err(Error::Capacity)));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 4094);
    fs::remove_file(root.path().join("4093")).unwrap();
    let queued = create().unwrap();
    let d = SessionDirectory::scan(root.path()).unwrap();
    let selected = d.prepare_resume(&d.summary("job").unwrap()).unwrap();
    assert_eq!(selected.snapshot().revision(), 1);
    assert_eq!(
        selected.snapshot().first_sequence(&binding, "o", "问"),
        Ok(1)
    );
    let view = selected.preview_inputs(queued.checkpoint()).unwrap();
    assert!(view.records().is_empty());
    assert_eq!(view.leaf(), 1);
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 4096);
}

#[test]
fn lost_enrollment_leaves_no_published_history() {
    let (root, directory, binding) = fixture();
    let result = create_first_with_inputs(
        &directory,
        &binding,
        "o",
        "问",
        |_| true,
        |mark| {
            assert_eq!(mark.position, 0);
            assert!(root.path().join("job.inputs").exists());
            assert!(!root.path().join("job.json").exists());
            assert_eq!(
                Session::open(root.path(), binding.clone()).err(),
                Some(Error::Busy)
            );
            Err(Error::Io)
        },
    );
    assert!(matches!(result, Err(Error::Io)));
    assert_eq!(
        Session::open(root.path(), binding.clone()).err(),
        Some(Error::Stale)
    );
    assert_eq!(
        directory.create_first(&binding, "o", "问").err(),
        Some(Error::Conflict)
    );
    assert!(!root.path().join("job.json").exists());
}

#[test]
fn enrollment_changed_before_publication() {
    let (root, directory, binding) = fixture();
    let result = create_first_with_inputs(
        &directory,
        &binding,
        "o",
        "问",
        |_| true,
        |_| {
            fs::write(root.path().join("job.inputs"), b"changed").unwrap();
            Ok(())
        },
    );
    assert!(matches!(result, Err(Error::Stale)));
    assert!(!root.path().join("job.json").exists());
}

// 在占名与首次写队列之间停机。低层 open 没有原单语义，禁止用它补建。
#[test]
fn a_lock_alone_is_never_admission() {
    let (root, directory, binding) = fixture();
    let path = root.path().join("job.lock");
    fs::write(&path, []).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let create = || {
        create_first_with_inputs(
            &directory,
            &binding,
            "o",
            "问",
            |_| true,
            |_| panic!("must not save"),
        )
    };
    assert!(matches!(create(), Err(Error::Conflict)));
    assert!(matches!(
        directory.create_first(&binding, "o", "问"),
        Err(Error::Conflict)
    ));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    let mut raw = Session::open(root.path(), binding.clone()).unwrap();
    assert!(raw.since(0).unwrap().is_empty());
    assert!(matches!(raw.inputs(), Err(Error::Stale)));
    drop(raw);
    let snapshot = Session::inspect(root.path(), &binding).unwrap().unwrap();
    assert_eq!(
        snapshot.first_sequence(&binding, "o", "问"),
        Err(Error::Stale)
    );
    assert!(matches!(create(), Err(Error::Conflict)));
}

#[test]
fn discovery_capacity_is_checked_for_queued_roots() {
    let (root, directory, binding) = fixture();
    let create = || {
        create_first_with_inputs(
            &directory,
            &binding,
            "o",
            "问",
            |_| true,
            |_| panic!("must not save"),
        )
    };
    for n in 0..256 {
        fs::write(root.path().join(format!("old{n}.json")), []).unwrap();
    }
    assert!(matches!(create(), Err(Error::Capacity)));
    fs::remove_file(root.path().join("old255.json")).unwrap();
    fs::File::create(root.path().join("old0.json"))
        .unwrap()
        .set_len(32 * 1024 * 1024)
        .unwrap();
    assert!(matches!(create(), Err(Error::Capacity)));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 255);
}
