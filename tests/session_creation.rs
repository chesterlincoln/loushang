use loushang::harness::{Action, Binding, Error, Session, SessionDirectory, State};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    sync::Barrier,
};
fn binding() -> Binding {
    Binding {
        session: "first".into(),
        product: "notes".into(),
        model: "local".into(),
        workspace: "lab".into(),
    }
}
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
#[test]
fn draft_is_inert_new_writer_is_exclusive_and_discoverable() {
    let root = home();
    let source = SessionDirectory::scan(root.path()).unwrap();
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    let writer = source.create(binding()).unwrap();
    assert_eq!(writer.binding(), &binding());
    assert_eq!(writer.state(), &State::Idle);
    assert!(writer.since(0).unwrap().is_empty());
    assert!(source.ids().is_empty());
    let now = SessionDirectory::scan(root.path()).unwrap();
    let summary = now.summary("first").unwrap();
    assert_eq!(summary.title(), None);
    assert_eq!(summary.revision(), 0);
    let choice = now.prepare_resume(&summary).unwrap();
    assert_eq!(choice.resume().err(), Some(Error::Busy));
    drop(writer);
    let resumed = now.prepare_resume(&summary).unwrap().resume().unwrap();
    assert_eq!(resumed.binding(), &binding());
    assert!(resumed.since(0).unwrap().is_empty());
}
#[test]
fn lost_receipt_never_resumes_or_interrupts() {
    let root = home();
    let source = SessionDirectory::scan(root.path()).unwrap();
    let mut first = source.create(binding()).unwrap();
    assert_eq!(source.create(binding()).err(), Some(Error::Conflict));
    first
        .apply(
            "prompt",
            Action::Begin {
                prompt: "unfinished".into(),
            },
        )
        .unwrap();
    drop(first);
    let file = root.path().join("first.json");
    let old = fs::read(&file).unwrap();
    for b in [
        binding(),
        Binding {
            workspace: "other".into(),
            ..binding()
        },
    ] {
        assert_eq!(source.create(b).err(), Some(Error::Conflict));
        assert_eq!(fs::read(&file).unwrap(), old);
    }
    let snapshot = Session::inspect(root.path(), &binding()).unwrap().unwrap();
    assert_eq!(snapshot.state(), &State::Running);
    assert_eq!(snapshot.revision(), 1);
}
#[test]
fn occupied_names_block_even_without_a_valid_history() {
    for name in ["first.json", "first.lock", "first.inputs"] {
        for link in [false, true] {
            let root = home();
            let source = SessionDirectory::scan(root.path()).unwrap();
            let target = root.path().join(name);
            if link {
                symlink(root.path().join("missing"), &target).unwrap()
            } else {
                fs::write(&target, b"").unwrap()
            }
            assert_eq!(source.create(binding()).err(), Some(Error::Conflict));
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
            assert_eq!(target.is_symlink(), link);
            if !link {
                assert!(fs::read(target).unwrap().is_empty())
            }
        }
    }
}
#[test]
fn racing_creators_do_not_turn_into_followers() {
    let root = home();
    let start = Barrier::new(8);
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    let source = SessionDirectory::scan(root.path()).unwrap();
                    start.wait();
                    match source.create(binding()) {
                        Ok(_) => 1,
                        Err(Error::Busy | Error::Conflict) => 0,
                        Err(e) => panic!("{e}"),
                    }
                })
            })
            .collect();
        assert_eq!(
            threads
                .into_iter()
                .map(|t| t.join().unwrap())
                .sum::<usize>(),
            1
        );
    });
}
#[test]
fn validate_before_reserving_and_reject_replaced_root() {
    let parent = home();
    let path = parent.path().join("selected");
    let make = || {
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap()
    };
    make();
    let source = SessionDirectory::scan(&path).unwrap();
    for id in ["", "../bad"] {
        assert_eq!(
            source
                .create(Binding {
                    session: id.into(),
                    ..binding()
                })
                .err(),
            Some(Error::Binding)
        );
    }
    let old = parent.path().join("moved");
    fs::rename(&path, &old).unwrap();
    make();
    assert_eq!(source.create(binding()).err(), Some(Error::Stale));
    for p in [old, path] {
        assert_eq!(fs::read_dir(p).unwrap().count(), 0);
    }
}
#[test]
fn leave_room_for_both_durable_names() {
    let root = home();
    let source = SessionDirectory::scan(root.path()).unwrap();
    for i in 0..4095 {
        fs::write(root.path().join(i.to_string()), []).unwrap();
    }
    assert_eq!(source.create(binding()).err(), Some(Error::Capacity));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 4095);
    fs::remove_file(root.path().join("0")).unwrap();
    drop(source.create(binding()).unwrap());
    assert_eq!(
        SessionDirectory::scan(root.path()).unwrap().ids(),
        &["first"]
    );
}
