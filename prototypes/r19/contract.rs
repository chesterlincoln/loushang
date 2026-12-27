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
