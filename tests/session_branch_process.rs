use loushang::harness::{Action, Binding, Error, ForkPoint, SessionDirectory};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};
#[test]
fn fork_with_fresh_reader() {
    if let Some(root) = std::env::var_os("LOUSHANG_BRANCH_FIXTURE") {
        let dir = SessionDirectory::scan(std::path::Path::new(&root)).unwrap();
        let item = dir.summary("child").unwrap();
        let session = dir.prepare_resume(&item).unwrap().resume().unwrap();
        assert_eq!(
            session.ancestry()[0].entries()[0].action,
            Action::Begin {
                prompt: "preserved".into()
            }
        );
        assert_eq!(session.ancestry()[0].session(), "parent");
        assert!(session.since(0).unwrap().is_empty());
        return;
    }
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let mut parent = dir
        .create(Binding {
            session: "parent".into(),
            model: "local".into(),
            product: "notes".into(),
            workspace: "lab".into(),
        })
        .unwrap();
    parent
        .apply(
            "start",
            Action::Begin {
                prompt: "preserved".into(),
            },
        )
        .unwrap();
    drop(parent);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    drop(
        dir.fork(&dir.summary("parent").unwrap(), ForkPoint::Tip, "child")
            .unwrap(),
    );
    for name in ["parent.json", "parent.lock"] {
        fs::remove_file(root.path().join(name)).unwrap();
    }
    let outcome = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "fork_with_fresh_reader"])
        .env("LOUSHANG_BRANCH_FIXTURE", root.path())
        .status()
        .unwrap();
    assert!(outcome.success());
    let path = root.path().join("child.json");
    let data = fs::read_to_string(&path).unwrap();
    assert!(data.contains("preserved"));
    fs::write(&path, data.replace("preserved", "changed")).unwrap();
    assert_eq!(
        SessionDirectory::scan(root.path())
            .unwrap()
            .summary("child")
            .err(),
        Some(Error::Corrupt)
    );
}
