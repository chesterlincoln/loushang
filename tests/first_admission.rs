use loushang::harness::{Action, Binding, Error, Session, SessionDirectory, State};
use std::{fs, os::unix::fs::PermissionsExt};
use tempfile::TempDir;

fn source() -> (TempDir, Binding) {
    let dir = tempfile::tempdir().unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let binding = Binding {
        session: "s1".into(),
        product: "desk".into(),
        workspace: "west".into(),
        model: "lab:west:writer".into(),
    };
    (dir, binding)
}

#[test]
fn invalid_input_cannot_reserve_a_name() {
    let (dir, binding) = source();
    let source = SessionDirectory::scan(dir.path()).unwrap();
    for (op, text) in [
        (" ", "ok"),
        ("ok", "\t"),
        (&"a".repeat(129), "ok"),
        ("ok", &"文".repeat(5462)),
    ] {
        assert!(matches!(
            source.create_first(&binding, op, text),
            Err(Error::Invalid)
        ));
    }
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    let writer = source
        .create_first(&binding, &"x".repeat(128), &"a".repeat(16384))
        .unwrap();
    assert_eq!(writer.session().state(), &State::Running);
}

#[test]
fn lost_response_and_conflicts_never_append_or_interrupt() {
    let (dir, binding) = source();
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let writer = source.create_first(&binding, "op", " 复核 ").unwrap();
    let entry = &writer.session().since(0).unwrap()[0];
    assert_eq!(entry.op, "user/op");
    assert_eq!(
        entry.action,
        Action::Begin {
            prompt: " 复核 ".into()
        }
    );
    drop(writer);
    let reopened = SessionDirectory::scan(dir.path()).unwrap();
    assert_eq!(reopened.ids(), ["s1"]);
    for text in [" 复核 ", "复核"] {
        assert!(matches!(
            reopened.create_first(&binding, "op", text),
            Err(Error::Conflict)
        ));
    }
    let item = reopened.summary("s1").unwrap();
    let selection = reopened.prepare_resume(&item).unwrap();
    let view = selection.snapshot();
    assert_eq!(view.first_sequence(&binding, "op", " 复核 "), Ok(1));
    assert_eq!(
        view.first_sequence(&binding, "op", "复核"),
        Err(Error::Conflict)
    );
    assert_eq!(
        view.first_sequence(&binding, "other", " 复核 "),
        Err(Error::Conflict)
    );
    let mut other = binding.clone();
    other.workspace = "east".into();
    assert_eq!(
        view.first_sequence(&other, "op", " 复核 "),
        Err(Error::Binding)
    );
    let visible = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(visible.revision(), 1);
    assert_eq!(visible.state(), &State::Running);
    // 只有另获授权的显式接管可中断旧活动，核对仍指向首条。
    drop(selection.resume().unwrap());
    let latest = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(latest.revision(), 2);
    assert_eq!(latest.first_sequence(&binding, "op", " 复核 "), Ok(1));
}

#[test]
fn occupied_name_and_later_identical_begin_do_not_prove_first_admission() {
    let (dir, binding) = source();
    let mut session = SessionDirectory::scan(dir.path())
        .unwrap()
        .create(binding.clone())
        .unwrap();
    let check = || {
        Session::inspect(dir.path(), &binding)
            .unwrap()
            .unwrap()
            .first_sequence(&binding, "op", "hi")
    };
    assert_eq!(check(), Err(Error::Stale));
    session
        .apply(
            "old",
            Action::Begin {
                prompt: "hi".into(),
            },
        )
        .unwrap();
    session.apply("end", Action::Interrupt).unwrap();
    session
        .apply(
            "user/op",
            Action::Begin {
                prompt: "hi".into(),
            },
        )
        .unwrap();
    assert_eq!(check(), Err(Error::Conflict));
}

#[test]
fn branch_with_an_identical_local_first_entry_is_not_a_new_root() {
    let (dir, mut binding) = source();
    let mut parent = SessionDirectory::scan(dir.path())
        .unwrap()
        .create(binding.clone())
        .unwrap();
    parent
        .apply(
            "prior",
            Action::Begin {
                prompt: "first".into(),
            },
        )
        .unwrap();
    parent.apply("end", Action::Interrupt).unwrap();
    drop(parent);
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let item = source.summary(&binding.session).unwrap();
    binding.session = "child".into();
    let mut child = source
        .fork(&item, loushang::harness::ForkPoint::Tip, &binding.session)
        .unwrap();
    child
        .apply(
            "user/op",
            Action::Begin {
                prompt: "hi".into(),
            },
        )
        .unwrap();
    let view = Session::inspect(dir.path(), &binding).unwrap().unwrap();
    assert_eq!(
        view.first_sequence(&binding, "op", "hi"),
        Err(Error::Conflict)
    );
}

#[test]
fn stale_scan_cannot_overfill_the_discovery_window() {
    let (dir, binding) = source();
    let index = SessionDirectory::scan(dir.path()).unwrap();
    for i in 0..256 {
        let other = Binding {
            session: format!("other-{i}"),
            ..binding.clone()
        };
        drop(index.create(other).unwrap());
    }
    assert!(matches!(
        index.create_first(&binding, "op", "text"),
        Err(Error::Capacity)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 512);
}

#[test]
fn exactly_one_concurrent_creator_owns_the_first_record() {
    let (dir, binding) = source();
    let barrier = std::sync::Barrier::new(2);
    let create = |text: &'static str| {
        let index = SessionDirectory::scan(dir.path()).unwrap();
        barrier.wait();
        match index.create_first(&binding, "op", text) {
            Ok(writer) => Some((text, writer)),
            Err(Error::Busy | Error::Conflict) => None,
            Err(e) => panic!("{e}"),
        }
    };
    let winners = std::thread::scope(|threads| {
        let a = threads.spawn(|| create("east"));
        let b = threads.spawn(|| create("west"));
        [a.join().unwrap(), b.join().unwrap()]
    });
    let mut winners = winners.into_iter().flatten();
    let (text, writer) = winners.next().unwrap();
    assert!(winners.next().is_none());
    let index = SessionDirectory::scan(dir.path()).unwrap();
    let item = index.summary(&binding.session).unwrap();
    let selection = index.prepare_resume(&item).unwrap();
    assert_eq!(
        selection.snapshot().first_sequence(&binding, "op", text),
        Ok(1)
    );
    assert_eq!(selection.resume().err(), Some(Error::Busy));
    drop(writer);
    assert_eq!(index.summary(&binding.session).unwrap().revision(), 1);
}

#[test]
fn the_entire_first_record_must_fit_before_reserving_a_name() {
    let (dir, binding) = source();
    let index = SessionDirectory::scan(dir.path()).unwrap();
    let other = Binding {
        session: "prior".into(),
        ..binding.clone()
    };
    drop(index.create(other).unwrap());
    // 模拟已占用的字节数，剩余空间可容空根，放不下首条。
    fs::OpenOptions::new()
        .write(true)
        .open(dir.path().join("prior.json"))
        .unwrap()
        .set_len(32 * 1024 * 1024 - 512)
        .unwrap();
    assert!(matches!(
        index.create_first(&binding, "op", &"x".repeat(1024)),
        Err(Error::Capacity)
    ));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}

#[test]
fn uncertain_or_corrupt_initial_publication_preserves_the_originals() {
    for damaged in ["s1.lock", "s1.json"] {
        let (dir, binding) = source();
        let index = SessionDirectory::scan(dir.path()).unwrap();
        drop(index.create_first(&binding, "op", "first").unwrap());
        fs::write(dir.path().join(damaged), []).unwrap();
        let originals =
            || ["s1.json", "s1.lock"].map(|name| fs::read(dir.path().join(name)).unwrap());
        let before = originals();
        let current = SessionDirectory::scan(dir.path()).unwrap();
        if damaged == "s1.lock" {
            let item = current.summary("s1").unwrap();
            assert_eq!(item.revision(), 1);
            assert_eq!(current.prepare_resume(&item).err(), Some(Error::Stale));
        } else {
            assert_eq!(current.summary("s1").err(), Some(Error::Corrupt));
        }
        assert!(matches!(
            current.create_first(&binding, "op", "first"),
            Err(Error::Conflict)
        ));
        assert_eq!(originals(), before);
    }
}
