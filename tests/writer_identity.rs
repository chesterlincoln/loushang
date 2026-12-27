use loushang::harness::{Action, Binding, Error, Session};
use std::{fs, os::unix::fs::PermissionsExt};
fn binding() -> Binding {
    Binding {
        session: "notes".into(),
        workspace: "home".into(),
        product: "notes".into(),
        model: "offline".into(),
    }
}
fn begin(prompt: &str) -> Action {
    Action::Begin {
        prompt: prompt.into(),
    }
}
fn private() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
#[test]
fn an_old_writer_must_not_overwrite_a_replacement_writer() {
    let dir = private();
    let mut old = Session::open(dir.path(), binding()).unwrap();
    let marker = dir.path().join("notes.lock");
    let archived = dir.path().join("moved");
    let log = dir.path().join("notes.json");
    let original = fs::read(&log).unwrap();
    fs::rename(&marker, &archived).unwrap();
    assert_eq!(
        Session::open(dir.path(), binding()).err(),
        Some(Error::Stale)
    );
    assert!(!marker.exists());
    assert_eq!(fs::read(&log).unwrap(), original);
    // Simulate out-of-band replacement with identical bytes on a new inode.
    // The old writer still holds the original lock and journal descriptors.
    fs::copy(archived, marker).unwrap();
    let mut replacement = Session::open(dir.path(), binding()).unwrap();
    replacement.apply("new", begin("new")).unwrap();
    let current = fs::read(dir.path().join("notes.json")).unwrap();
    let receipt = old.apply("old", begin("old"));
    assert_eq!(receipt, Err(Error::Io));
    assert_eq!(fs::read(dir.path().join("notes.json")).unwrap(), current);
    assert_eq!(old.apply("retry", begin("again")), Err(Error::Io));
}
#[test]
fn redirected_directory_cannot_acknowledge_an_invisible_operation() {
    let dir = private();
    let path = dir.path().join("live");
    let create = || {
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap()
    };
    create();
    let mut old = Session::open(&path, binding()).unwrap();
    fs::rename(&path, dir.path().join("retired")).unwrap();
    create();
    assert_eq!(old.apply("orphan", begin("gone")), Err(Error::Io));
}
#[test]
fn changing_only_the_log_cannot_be_silently_overwritten() {
    let dir = private();
    let mut owner = Session::open(dir.path(), binding()).unwrap();
    let log = dir.path().join("notes.json");
    fs::rename(&log, dir.path().join("previous")).unwrap();
    fs::write(&log, b"replacement").unwrap();
    fs::set_permissions(&log, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(owner.apply("update", begin("hello")), Err(Error::Io));
    assert_eq!(fs::read(log).unwrap(), b"replacement");
}
#[test]
fn approval_requires_the_original_lock_and_freezes_on_loss() {
    let dir = private();
    let mut writer = Session::open(dir.path(), binding()).unwrap();
    writer.apply("begin", begin("hello")).unwrap();
    writer
        .apply(
            "draft",
            Action::Assistant {
                text: String::new(),
                calls: vec!["write".into()],
            },
        )
        .unwrap();
    writer
        .apply(
            "ask",
            Action::Propose {
                call: "write".into(),
                summary: "add a note".into(),
                version: "v1".into(),
                expires: 20,
            },
        )
        .unwrap();
    let lock = dir.path().join("notes.lock");
    let held = dir.path().join("held");
    fs::rename(&lock, &held).unwrap();
    let decide = Action::Decide {
        approve: true,
        proposal: 3,
        version: "v1".into(),
        now: 10,
    };
    assert_eq!(writer.apply("accept", decide.clone()), Err(Error::Io));
    fs::rename(&held, &lock).unwrap();
    assert_eq!(writer.apply("accept", decide), Err(Error::Io));
    assert_eq!(writer.recover(), Err(Error::Io));
    assert_eq!(
        Session::inspect(dir.path(), &binding())
            .unwrap()
            .unwrap()
            .revision(),
        3
    );
}
#[test]
fn no_op_recovery_detects_a_changed_marker() {
    let dir = private();
    let mut owner = Session::open(dir.path(), binding()).unwrap();
    fs::write(dir.path().join("notes.lock"), b"0").unwrap();
    assert_eq!(owner.recover(), Err(Error::Io));
}
#[test]
fn same_length_change_is_detected_even_on_duplicate() {
    let dir = private();
    let mut owner = Session::open(dir.path(), binding()).unwrap();
    owner.apply("create", begin("hello")).unwrap();
    let path = dir.path().join("notes.json");
    let content = fs::read_to_string(&path).unwrap().replace("hello", "other");
    fs::write(&path, &content).unwrap();
    assert_eq!(owner.apply("create", begin("hello")), Err(Error::Io));
    assert_eq!(fs::read_to_string(path).unwrap(), content);
}
#[test]
fn other_sessions_are_independent_but_the_private_root_is_required() {
    let dir = private();
    let mut a = Session::open(dir.path(), binding()).unwrap();
    let mut b = Session::open(
        dir.path(),
        Binding {
            session: "another".into(),
            ..binding()
        },
    )
    .unwrap();
    for n in 0..4 {
        for s in [&mut a, &mut b] {
            let id = format!("save-{n}");
            assert!(s.apply(&id, begin("draft")).unwrap().fresh);
            assert!(!s.apply(&id, begin("draft")).unwrap().fresh);
            s.recover().unwrap();
        }
    }
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(a.apply("end", begin("last")), Err(Error::Io));
    assert_eq!(b.recover(), Err(Error::Io));
}

#[test]
fn identical_bytes_at_a_new_inode_do_not_carry_ownership() {
    for name in ["notes.lock", "notes.json"] {
        let dir = private();
        let mut writer = Session::open(dir.path(), binding()).unwrap();
        let path = dir.path().join(name);
        let content = fs::read(&path).unwrap();
        let mut temp = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        std::io::Write::write_all(&mut temp, &content).unwrap();
        temp.persist(&path).unwrap();
        assert_eq!(writer.apply("old", begin("a")), Err(Error::Io));
        assert_eq!(fs::read(&path).unwrap(), content);
        assert!(writer.since(0).unwrap().is_empty());
    }
}

#[test]
fn moving_only_the_files_cannot_rebind_a_live_writer() {
    let dir = private();
    let old = dir.path().join("old");
    let live = dir.path().join("live");
    let create = || {
        fs::create_dir(&live).unwrap();
        fs::set_permissions(&live, fs::Permissions::from_mode(0o700)).unwrap()
    };
    create();
    let mut writer = Session::open(&live, binding()).unwrap();
    fs::rename(&live, &old).unwrap();
    create();
    for name in ["notes.lock", "notes.json"] {
        fs::rename(old.join(name), live.join(name)).unwrap();
    }
    assert_eq!(writer.apply("old", begin("a")), Err(Error::Io));
    assert_eq!(
        Session::inspect(&live, &binding())
            .unwrap()
            .unwrap()
            .revision(),
        0
    );
    assert_eq!(fs::read_dir(&old).unwrap().count(), 0);
}

#[test]
fn link_and_private_mode_checks_continue_after_open() {
    for name in ["notes.lock", "notes.json"] {
        for link in [true, false] {
            let dir = private();
            let mut writer = Session::open(dir.path(), binding()).unwrap();
            let path = dir.path().join(name);
            if link {
                fs::hard_link(&path, dir.path().join("copy")).unwrap();
            } else {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            }
            assert_eq!(writer.apply("old", begin("a")), Err(Error::Io));
        }
    }
}

#[test]
fn invalid_nonempty_marker_blocks_recovery_before_interrupt() {
    let dir = private();
    let mut writer = Session::open(dir.path(), binding()).unwrap();
    writer.apply("start", begin("hello")).unwrap();
    drop(writer);
    let path = dir.path().join("notes.json");
    let before = fs::read(&path).unwrap();
    for content in ["0", "11", "1\n"] {
        fs::write(dir.path().join("notes.lock"), content).unwrap();
        assert!(matches!(
            Session::open(dir.path(), binding()),
            Err(Error::Corrupt)
        ));
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}
