use loushang::harness::{
    Action, Binding, Error, ForkPoint, Session, SessionDirectory, State,
    inputs::{Change, Lane, Request},
};
use std::{fs, os::unix::fs::PermissionsExt};
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn b() -> Binding {
    Binding {
        session: "record".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    }
}

#[test]
fn never_delete_newer_or_active_history() {
    let root = home();
    let mut s = SessionDirectory::scan(root.path())
        .unwrap()
        .create(b())
        .unwrap();
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let old = dir.summary("record").unwrap();
    assert_eq!(dir.retire(&old, "old", None).err(), Some(Error::Busy));
    s.apply(
        "request",
        Action::Begin {
            prompt: "private".into(),
        },
    )
    .unwrap();
    drop(s);
    let path = root.path().join("record.json");
    let saved = fs::read(&path).unwrap();
    assert_eq!(dir.retire(&old, "old", None).err(), Some(Error::Stale));
    let item = dir.summary("record").unwrap();
    assert_eq!(dir.retire(&item, "active", None).err(), Some(Error::State));
    assert_eq!(dir.preview(&item).unwrap().state(), &State::Running);
    assert_eq!(fs::read(path).unwrap(), saved);
}

#[test]
fn lost_receipt_is_reconciled_without_recreating_or_touching_the_copy() {
    let root = home();
    let mut s = SessionDirectory::scan(root.path())
        .unwrap()
        .create(b())
        .unwrap();
    s.rename("title", 0, "private").unwrap();
    drop(s);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("record").unwrap();
    let copy = dir
        .fork(&item, ForkPoint::Tip, "copy")
        .unwrap()
        .binding()
        .clone();
    let expected = item.retirement_key(None);
    assert_eq!(
        dir.retire(&item, "../bad", None).err(),
        Some(Error::Invalid)
    );
    let first = dir.retire(&item, "remove", None).unwrap();
    assert_eq!(first.revision, 1);
    assert_eq!(first.selection, expected);
    assert!(!first.remaining_inputs);
    let file = root.path().join("record.json");
    let saved = fs::read_to_string(&file).unwrap();
    assert!(!saved.contains("private"));
    assert!(dir.summary("record").is_err());
    assert!(Session::open(root.path(), b()).is_err());
    assert_eq!(dir.create(b()).err(), Some(Error::Conflict));
    assert_eq!(dir.retire(&item, "remove", None).unwrap(), first);
    assert_eq!(
        dir.retire(&item, "other", None).err(),
        Some(Error::Conflict)
    );
    let now = SessionDirectory::scan(root.path()).unwrap();
    let proof = now.retirement("record").unwrap().unwrap();
    assert_eq!(proof, first);
    assert_eq!(now.finish_retirement(&proof).unwrap(), first);
    assert_eq!(fs::read_to_string(file).unwrap(), saved);
    let view = Session::inspect(root.path(), &copy).unwrap().unwrap();
    assert_eq!(
        view.ancestry()[0].entries()[0].action,
        Action::Rename {
            expected: 0,
            name: "private".into()
        }
    );
}

#[test]
fn do_not_destroy_a_held_input_or_a_replaced_queue() {
    let root = home();
    let mut s = SessionDirectory::scan(root.path())
        .unwrap()
        .create(b())
        .unwrap();
    let empty = s.create_inputs().unwrap().checkpoint();
    s.apply(
        "request",
        Action::Begin {
            prompt: "work".into(),
        },
    )
    .unwrap();
    let input = s.inputs().unwrap();
    s.change_inputs(
        &input,
        Request {
            id: "new".into(),
            operator: "owner".into(),
            change: Change::Submit {
                lane: Lane::Steering,
                text: "private".into(),
                configuration: "v1".into(),
            },
        },
    )
    .unwrap();
    s.recover().unwrap();
    let held = s.inputs().unwrap().checkpoint();
    drop(s);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("record").unwrap();
    use loushang::harness::retention::{Block, Removal};
    let pending = Removal::plan(&item, "pending", Some(&held)).unwrap();
    assert_eq!(
        pending.inspect(&dir, Some(&held), |_| Ok(())),
        Err(Block::Storage(Error::State))
    );
    for mark in [None, Some(&empty)] {
        assert_eq!(dir.retire(&item, "remove", mark).err(), Some(Error::Stale));
    }
    assert_eq!(
        dir.retire(&item, "remove", Some(&held)).err(),
        Some(Error::State)
    );
    let mut s = dir.prepare_resume(&item).unwrap().resume().unwrap();
    let view = s.inputs().unwrap();
    s.change_inputs(
        &view,
        Request {
            id: "withdraw".into(),
            operator: "owner".into(),
            change: Change::Withdraw {
                target: "new".into(),
            },
        },
    )
    .unwrap();
    let latest = s.inputs().unwrap().checkpoint();
    drop(s);
    for mark in [&held, &latest] {
        assert_eq!(
            pending.retire(&dir, Some(mark), |_| Ok(())),
            Err(Block::Storage(Error::Stale))
        );
    }
    assert_eq!(
        dir.retire(&item, "remove", Some(&held)).err(),
        Some(Error::Stale)
    );
    let receipt = dir.retire(&item, "remove", Some(&latest)).unwrap();
    assert!(receipt.remaining_inputs);
    let path = root.path().join("record.inputs");
    let original = fs::read(&path).unwrap();
    fs::write(&path, b"other").unwrap();
    assert_eq!(dir.finish_retirement(&receipt).err(), Some(Error::Stale));
    assert_eq!(fs::read(&path).unwrap(), b"other");
    fs::write(&path, original).unwrap();
    let now = SessionDirectory::scan(root.path()).unwrap();
    let proof = now.retirement("record").unwrap().unwrap();
    let final_receipt = now.finish_retirement(&proof).unwrap();
    assert!(!final_receipt.remaining_inputs);
    assert!(!path.exists());
    assert_eq!(now.finish_retirement(&proof).unwrap(), final_receipt);
    assert_eq!(
        dir.retire(&item, "remove", Some(&latest)).unwrap(),
        final_receipt
    );
    assert_eq!(
        dir.retire(&item, "remove", Some(&held)).err(),
        Some(Error::Conflict)
    );
}

#[test]
fn pending_executing_and_unresolved_are_never_recovered_by_cleanup() {
    use loushang::harness::Entry;
    use sha2::{Digest, Sha256};
    for phase in 0..4 {
        let root = home();
        let mut session = SessionDirectory::scan(root.path())
            .unwrap()
            .create(b())
            .unwrap();
        session
            .apply(
                "prompt",
                Action::Begin {
                    prompt: "check".into(),
                },
            )
            .unwrap();
        session
            .apply(
                "response",
                Action::Assistant {
                    text: "plan".into(),
                    calls: vec!["run".into()],
                },
            )
            .unwrap();
        session
            .apply(
                "intent",
                Action::Propose {
                    call: "run".into(),
                    summary: "check".into(),
                    version: "v".into(),
                    expires: 9,
                },
            )
            .unwrap();
        if phase > 0 {
            session
                .apply(
                    "approval",
                    Action::Decide {
                        proposal: 3,
                        approve: true,
                        version: "v".into(),
                        now: 1,
                    },
                )
                .unwrap();
        }
        if phase > 1 {
            session.recover().unwrap();
        }
        let mut entries = session.since(0).unwrap().to_vec();
        drop(session);
        let path = root.path().join("record.json");
        if phase == 3 {
            entries.push(Entry {
                sequence: 6,
                op: "legacy".into(),
                action: Action::Resolve {
                    note: "observed".into(),
                },
            });
            let digest = format!(
                "{:x}",
                Sha256::digest(serde_json::to_vec(&(b(), &entries)).unwrap())
            );
            fs::write(
                &path,
                serde_json::json!({"binding":b(),"entries":entries,"format":1,"digest":digest})
                    .to_string(),
            )
            .unwrap();
        }
        let old = fs::read(&path).unwrap();
        let dir = SessionDirectory::scan(root.path()).unwrap();
        let item = dir.summary("record").unwrap();
        assert_eq!(
            dir.retire(&item, "obsolete", None),
            Err(if phase == 3 {
                Error::Version
            } else {
                Error::State
            })
        );
        assert_eq!(fs::read(&path).unwrap(), old);
        assert_eq!(dir.preview(&item).unwrap().since(0).unwrap(), entries);
    }
}

#[test]
fn same_revision_different_bytes_and_replaced_source_are_stale() {
    let root = home();
    drop(
        SessionDirectory::scan(root.path())
            .unwrap()
            .create(b())
            .unwrap(),
    );
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("record").unwrap();
    let path = root.path().join("record.json");
    let mut original = fs::read(&path).unwrap();
    original.push(b' ');
    fs::write(&path, &original).unwrap();
    assert_eq!(dir.retire(&item, "clear", None), Err(Error::Stale));
    let latest = dir.summary("record").unwrap();
    let other = SessionDirectory::scan(root.path()).unwrap();
    assert_eq!(other.retire(&latest, "clear", None), Err(Error::Stale));
    let replacement = home();
    let old = replacement.path().join("old");
    fs::rename(root.path(), &old).unwrap();
    fs::create_dir(root.path()).unwrap();
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(dir.retire(&latest, "clear", None), Err(Error::Stale));
    assert_eq!(fs::read(old.join("record.json")).unwrap(), original);
}

#[test]
fn links_are_refused_and_the_target_is_untouched() {
    let root = home();
    let mut writer = SessionDirectory::scan(root.path())
        .unwrap()
        .create(b())
        .unwrap();
    let checkpoint = writer.create_inputs().unwrap().checkpoint();
    drop(writer);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("record").unwrap();
    let proof = dir.retire(&item, "clear", Some(&checkpoint)).unwrap();
    let queue = root.path().join("record.inputs");
    let target = root.path().join("external");
    let original = fs::read(&queue).unwrap();
    fs::rename(&queue, &target).unwrap();
    std::os::unix::fs::symlink(&target, &queue).unwrap();
    assert_eq!(dir.finish_retirement(&proof), Err(Error::Denied));
    assert!(queue.is_symlink());
    fs::remove_file(&queue).unwrap();
    fs::hard_link(&target, &queue).unwrap();
    assert!(dir.finish_retirement(&proof).is_err());
    assert_eq!(fs::read(&queue).unwrap(), original);
    assert_eq!(fs::read(&target).unwrap(), original);
}

#[test]
fn full_directory_and_two_finishers_leave_one_receipt() {
    let root = home();
    let mut writer = SessionDirectory::scan(root.path())
        .unwrap()
        .create(b())
        .unwrap();
    let checkpoint = writer.create_inputs().unwrap().checkpoint();
    drop(writer);
    for n in 0..4093 {
        fs::write(root.path().join(n.to_string()), []).unwrap();
    }
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("record").unwrap();
    let saved = dir.retire(&item, "clear", Some(&checkpoint)).unwrap();
    let second = SessionDirectory::scan(root.path()).unwrap();
    let barrier = std::sync::Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let finish = |source: &SessionDirectory| {
            barrier.wait();
            source.finish_retirement(&saved)
        };
        let primary = &dir;
        let first = scope.spawn(move || finish(primary));
        [finish(&second), first.join().unwrap()]
    });
    let final_record = dir.retirement("record").unwrap().unwrap();
    assert!(!final_record.remaining_inputs);
    assert!(results.contains(&Ok(final_record.clone())));
    for result in results {
        assert!(result == Err(Error::Busy) || result == Ok(final_record.clone()));
    }
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 4095);
    SessionDirectory::scan(root.path()).unwrap();
}
