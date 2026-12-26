use loushang::harness::{Action, Binding, Error, Session, SessionDirectory, State};
use std::os::unix::fs::PermissionsExt;
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn b(id: &str) -> Binding {
    Binding {
        session: id.into(),
        workspace: "repo".into(),
        model: "offline".into(),
        product: "notes".into(),
    }
}
#[test]
fn title_is_a_revision_not_an_identity_or_an_authorization() {
    let root = home();
    let mut s = Session::open(root.path(), b("a")).unwrap();
    let mut other = Session::open(root.path(), b("b")).unwrap();
    let list = SessionDirectory::scan(root.path()).unwrap();
    let old = list.summary("a").unwrap();
    assert_eq!(old.title(), None);
    let r = s.rename("one", 0, "  项目进展  ").unwrap();
    assert!(r.fresh && !r.permits_execution());
    assert_eq!(s.title(), Some("项目进展"));
    assert_eq!(s.binding(), &b("a"));
    assert_eq!(Session::open(root.path(), b("a")).err(), Some(Error::Busy));
    other.rename("one", 0, "项目进展").unwrap();
    assert_eq!(list.preview(&old).err(), Some(Error::Stale));
    let latest = list.summary("a").unwrap();
    assert_eq!(latest.title(), Some("项目进展"));
    assert_eq!(list.preview(&latest).unwrap().title(), latest.title());
    assert_eq!(s.rename("two", 0, "过期"), Err(Error::Stale));
    s.rename("two", 1, "第二版").unwrap();
    drop(s);
    let snapshot = Session::inspect(root.path(), &b("a")).unwrap().unwrap();
    assert_eq!(
        snapshot.find("one").unwrap().action,
        Action::Rename {
            expected: 0,
            name: "项目进展".into()
        }
    );
    assert_eq!(snapshot.title(), Some("第二版"));
    let mut s = Session::open(root.path(), b("a")).unwrap();
    let retry = s.rename("one", 0, "项目进展").unwrap();
    assert_eq!(retry.sequence, r.sequence);
    assert!(!retry.fresh && !retry.permits_execution());
    assert_eq!(s.title(), Some("第二版"));
    assert_eq!(other.title(), Some("项目进展"));
    assert_eq!(s.rename("one", 2, "项目进展"), Err(Error::Conflict));
    assert_eq!(s.rename("one", 0, "覆盖"), Err(Error::Conflict));
    assert_eq!(s.since(0).unwrap().len(), 2);
    assert_eq!(s.rename("new", 2, "第二版").unwrap().sequence, 3);
}
#[test]
fn non_idle_refuses_changes_without_losing_the_old_receipt() {
    let root = home();
    let mut s = Session::open(root.path(), b("a")).unwrap();
    s.rename("one", 0, "原名").unwrap();
    s.apply(
        "go",
        Action::Begin {
            prompt: "answer".into(),
        },
    )
    .unwrap();
    assert_eq!(s.rename("later", 2, "新名"), Err(Error::State));
    assert!(!s.rename("one", 0, "原名").unwrap().fresh);
    assert_eq!(s.state(), &State::Running);
    assert_eq!(s.title(), Some("原名"));
    assert_eq!(s.since(0).unwrap().len(), 2);
    s.apply("stop", Action::Interrupt).unwrap();
    assert_eq!(s.rename("later", 2, "新名"), Err(Error::Stale));
    s.rename("later", 3, "新名").unwrap();
    assert_eq!(s.title(), Some("新名"));
}
#[test]
fn unicode_boundaries_and_no_raw_append() {
    let root = home();
    let mut s = Session::open(root.path(), b("a")).unwrap();
    for invalid in [
        "".into(),
        "  ".into(),
        "x\0y".into(),
        "x\ny".into(),
        "a\u{2028}b".into(),
        "a\u{2029}b".into(),
        "书".repeat(257),
    ] {
        assert_eq!(s.rename("op", 0, &invalid), Err(Error::Invalid));
    }
    assert_eq!(
        s.apply(
            "op",
            Action::Rename {
                expected: 0,
                name: "bypass".into()
            }
        ),
        Err(Error::Denied)
    );
    assert_eq!(s.rename("", 0, "a"), Err(Error::Invalid));
    assert_eq!(s.title(), None);
    let name = "📚".repeat(256);
    s.rename("op", 0, &format!("\t{name}\n")).unwrap();
    assert_eq!(s.title(), Some(name.as_str()));
    assert_eq!(s.since(0).unwrap().len(), 1);
}

#[test]
fn a_title_cannot_interleave_with_permission_or_an_unconfirmed_operation() {
    use loushang::harness::Disposition;
    let root = home();
    let mut s = Session::open(root.path(), b("a")).unwrap();
    s.rename("old", 0, "draft").unwrap();
    s.apply(
        "start",
        Action::Begin {
            prompt: "record".into(),
        },
    )
    .unwrap();
    s.apply(
        "batch",
        Action::Assistant {
            text: String::new(),
            calls: vec!["a".into()],
        },
    )
    .unwrap();
    s.apply(
        "ask",
        Action::Propose {
            call: "a".into(),
            summary: "save".into(),
            version: "v".into(),
            expires: 10,
        },
    )
    .unwrap();
    assert_eq!(s.rename("new", 4, "other"), Err(Error::State));
    assert_eq!(s.rename("start", 4, "other"), Err(Error::Conflict));
    s.apply(
        "ok",
        Action::Decide {
            proposal: 4,
            approve: true,
            version: "v".into(),
            now: 1,
        },
    )
    .unwrap();
    assert_eq!(s.rename("new", 5, "other"), Err(Error::State));
    let exec = s.take_execution().unwrap();
    s.recover().unwrap();
    assert_eq!(s.rename("new", 6, "other"), Err(Error::State));
    s.apply(
        "checked",
        Action::Note {
            note: "present".into(),
        },
    )
    .unwrap();
    assert!(!s.rename("old", 0, "draft").unwrap().fresh);
    assert_eq!(s.rename("new", 7, "other"), Err(Error::State));
    s.reconcile("final", &exec.confirm(Disposition::NotStarted))
        .unwrap();
    s.rename("new", 8, "other").unwrap();
    drop(s);
    let mut s = Session::open(root.path(), b("a")).unwrap();
    assert_eq!(s.title(), Some("other"));
    assert_eq!(s.state(), &State::Idle);
    assert!(!s.rename("new", 8, "other").unwrap().fresh);
    assert_eq!(s.since(0).unwrap().len(), 9);
}

#[test]
fn replays_require_a_canonical_name_correct_sequence_and_new_format() {
    use loushang::harness::Entry;
    use sha2::{Digest, Sha256};
    let root = home();
    drop(Session::open(root.path(), b("a")).unwrap());
    for (format, expected, name, error) in [
        (3, 1, "text", Error::Corrupt),
        (3, 0, "   ", Error::Corrupt),
        (3, 0, " trim ", Error::Corrupt),
        (3, 0, "a\nb", Error::Corrupt),
        (2, 0, "text", Error::Version),
        (1, 0, "text", Error::Version),
    ] {
        let entries = [Entry {
            op: "first".into(),
            sequence: 1,
            action: Action::Rename {
                expected,
                name: name.into(),
            },
        }];
        let binding = b("a");
        let digest = format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&(&binding, &entries)).unwrap())
        );
        let log = serde_json::json!({"format":format,"binding":binding,"entries":entries,"digest":digest});
        std::fs::write(root.path().join("a.json"), log.to_string()).unwrap();
        assert_eq!(Session::inspect(root.path(), &binding).err(), Some(error));
    }
}
