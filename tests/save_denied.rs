//! Non-root Linux. The original log remains present and readable throughout.
use loushang::harness::{Action, Binding, Error, SessionDirectory, State};
use std::fs;
use std::os::unix::fs::PermissionsExt;

#[test]
fn restoring_directory_access_does_not_revive_a_failed_writer() {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut session = SessionDirectory::scan(root.path())
        .unwrap()
        .create(Binding {
            product: "notes".into(),
            session: "draft".into(),
            workspace: "desk".into(),
            model: "offline".into(),
        })
        .unwrap();
    let initial = fs::read(root.path().join("draft.json")).unwrap();
    let begin = Action::Begin {
        prompt: "review".into(),
    };
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let attempted = session.apply("accept", begin.clone());
    fs::set_permissions(root.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(attempted, Err(Error::Io));
    assert_eq!(session.state(), &State::Idle);
    assert!(session.since(0).unwrap().is_empty());
    assert_eq!(session.apply("accept", begin), Err(Error::Io));
    assert_eq!(fs::read(root.path().join("draft.json")).unwrap(), initial);
}
