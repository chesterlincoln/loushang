use loushang::hosting::{
    Cancellation, Command, Error, Grant, Operation, Workspace, edit::Replacement,
};
use std::{fs, path::Path, time::Duration};

fn open(root: &Path) -> Result<Workspace, Error> {
    Workspace::open(
        root,
        ["config", "reference"]
            .map(|name| Grant {
                path: name.into(),
                writable: name == "config",
            })
            .into(),
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config"), "价=7").unwrap();
    fs::write(dir.path().join("reference"), "ref").unwrap();
    dir
}

#[test]
fn invalid_text_is_denied_across_consumers_and_stops_check_before_launch() {
    let dir = fixture();
    let path = dir.path().join("reference");
    let mut w = open(dir.path()).unwrap();
    let cancel = Cancellation::new();
    let source = w.edit_source("config", &cancel).unwrap();
    let check = w.plan(Operation::Check).unwrap();
    for body in [b"private\xff".as_slice(), b"private\xe4\xbd", b"private\0"] {
        fs::write(&path, body).unwrap();
        assert_eq!(open(dir.path()).err(), Some(Error::Denied));
        assert_eq!(w.read("reference"), Err(Error::Denied));
        assert_eq!(w.read("config").unwrap(), "价=7");
        assert_eq!(w.fingerprint(), Err(Error::Denied));
        assert_eq!(w.plan(Operation::Check).err(), Some(Error::Denied));
        assert_eq!(w.edit_source("config", &cancel).err(), Some(Error::Denied));
        let change = Replacement {
            byte: 4,
            expected: "7",
            text: "8",
        };
        assert_eq!(
            w.plan_edit(&source, &[change], &cancel).err(),
            Some(Error::Denied)
        );
    }
    assert_eq!(w.start_check(check, &cancel).err(), Some(Error::Denied));
    assert!(w.pending_check().is_none());
    fs::write(path, "valid").unwrap();
    assert_eq!(w.read("reference").unwrap(), "valid");
    assert_ne!(w.fingerprint().unwrap(), source.fingerprint());
}

#[test]
fn size_authorization_and_early_cancellation_remain_distinct() {
    let dir = fixture();
    let w = open(dir.path()).unwrap();
    let file = dir.path().join("config");
    fs::write(&file, vec![b'a'; 256 * 1024]).unwrap();
    assert_eq!(w.read("config").unwrap().len(), 256 * 1024);
    fs::write(&file, vec![b'a'; 256 * 1024 + 1]).unwrap();
    assert_eq!(w.read("config"), Err(Error::Limit));
    assert_eq!(w.read("missing"), Err(Error::Denied));
    let cancel = Cancellation::new();
    assert_eq!(
        w.edit_source("reference", &cancel).err(),
        Some(Error::Denied)
    );
    cancel.cancel();
    assert_eq!(
        w.edit_source("config", &cancel).err(),
        Some(Error::Cancelled)
    );
}

#[tokio::test]
async fn reappearing_same_bytes_do_not_authorize_overwrite() {
    let dir = fixture();
    let mut w = open(dir.path()).unwrap();
    let file = dir.path().join("config");
    let plan = w
        .plan(Operation::Write {
            path: "config".into(),
            text: "new".into(),
        })
        .unwrap();
    fs::rename(&file, dir.path().join("saved")).unwrap();
    fs::write(&file, "价=7").unwrap();
    assert_eq!(
        w.execute(plan, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert_eq!(fs::read_to_string(file).unwrap(), "价=7");
}

#[test]
fn replacement_root_is_a_conflict_but_a_symlink_is_denied() {
    let dir = fixture();
    let w = open(dir.path()).unwrap();
    let file = dir.path().join("config");
    fs::rename(&file, dir.path().join("saved")).unwrap();
    std::os::unix::fs::symlink("saved", file).unwrap();
    assert_eq!(w.read("config"), Err(Error::Denied));
    let outer = tempfile::tempdir().unwrap();
    fs::rename(dir.path(), outer.path().join("moved")).unwrap();
    fs::create_dir(dir.path()).unwrap();
    assert_eq!(w.read("config"), Err(Error::Conflict));
}
