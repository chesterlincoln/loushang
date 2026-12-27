use loushang::harness::{Action, Binding, Error, Session, SessionDirectory};
use std::os::unix::fs::PermissionsExt;

fn setup() -> (tempfile::TempDir, Binding, Session) {
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let id = Binding {
        session: "a".into(),
        product: "work".into(),
        workspace: "east".into(),
        model: "offline".into(),
    };
    let session = SessionDirectory::scan(home.path())
        .unwrap()
        .create(id.clone())
        .unwrap();
    (home, id, session)
}

#[test]
fn two_writers_and_a_lost_reply() {
    let (home, id, mut first) = setup();
    let directory = SessionDirectory::scan(home.path()).unwrap();
    let selected = directory.summary("a").unwrap();
    let before = directory.preview(&selected).unwrap();
    assert_eq!(selected.revision(), 0);
    assert!(matches!(
        Session::open(home.path(), id.clone()),
        Err(Error::Busy)
    ));
    first.rename("one", 0, " 月报 ").unwrap();
    drop(first);
    assert!(matches!(directory.preview(&selected), Err(Error::Stale)));
    let mut second = Session::open(home.path(), id.clone()).unwrap();
    assert_eq!(second.rename("two", 0, "终稿"), Err(Error::Stale));
    second.rename("three", 1, "复核").unwrap();
    let log = std::fs::read(home.path().join("a.json")).unwrap();
    let view = directory.preview(&directory.summary("a").unwrap()).unwrap();
    assert_eq!(before.rename_sequence(&id, "one", 0, "月报"), Ok(None));
    assert_eq!(view.rename_sequence(&id, "two", 0, "终稿"), Ok(None));
    assert_eq!(view.rename_sequence(&id, "one", 0, "月报"), Ok(Some(1)));
    assert_eq!(view.rename_sequence(&id, "three", 1, " 复核 "), Ok(Some(2)));
    assert_eq!(view.title(), Some("复核"));
    assert_eq!(view.binding(), &id);
    assert_eq!(view.revision(), 2);
    assert_eq!(std::fs::read(home.path().join("a.json")).unwrap(), log);
    assert!(!second.rename("one", 0, "月报").unwrap().fresh);
    assert_eq!(second.title(), Some("复核"));
}

#[test]
fn must_match_identity_kind_operation_and_arguments() {
    let (home, id, mut writer) = setup();
    writer.rename("one", 0, "名称").unwrap();
    writer
        .apply(
            "turn",
            Action::Begin {
                prompt: "名称".into(),
            },
        )
        .unwrap();
    let view = Session::inspect(home.path(), &id).unwrap().unwrap();
    for (op, rev, name) in [("one", 1, "名称"), ("one", 0, "不同"), ("turn", 1, "名称")] {
        assert_eq!(
            view.rename_sequence(&id, op, rev, name),
            Err(Error::Conflict)
        );
    }
    for (op, name) in [
        ("", "名称"),
        ("missing", "  "),
        ("one", "x\ny"),
        (&"a".repeat(257), "名称"),
        ("one", &"名".repeat(257)),
    ] {
        assert_eq!(view.rename_sequence(&id, op, 0, name), Err(Error::Invalid));
    }
    let mut other = id.clone();
    other.workspace = "west".into();
    assert_eq!(
        view.rename_sequence(&other, "one", 0, "名称"),
        Err(Error::Binding)
    );
    assert_eq!(view.rename_sequence(&other, "", 0, ""), Err(Error::Binding));
    assert_eq!(view.rename_sequence(&id, "one", 0, "名称"), Ok(Some(1)));
}

#[test]
fn same_operation_in_an_ancestor_is_not_a_local_receipt() {
    let (home, binding, mut parent) = setup();
    parent.rename("one", 0, "原件").unwrap();
    drop(parent);
    let directory = SessionDirectory::scan(home.path()).unwrap();
    let from = directory.summary(&binding.session).unwrap();
    let mut branch = directory
        .fork(&from, loushang::harness::ForkPoint::Tip, "branch")
        .unwrap();
    let child = branch.binding().clone();
    let query = || {
        let view = Session::inspect(home.path(), &child).unwrap().unwrap();
        assert_eq!(view.ancestry()[0].entries()[0].op, "one");
        view.rename_sequence(&child, "one", 0, "原件")
    };
    assert_eq!(query(), Ok(None));
    branch.rename("one", 0, "本地").unwrap();
    assert_eq!(query(), Err(Error::Conflict));
}
