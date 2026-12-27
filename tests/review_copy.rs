use loushang::hosting::{
    Cancellation, Error, Grant, Operation, Workspace, WorkspaceRoots, edit::Replacement,
};
use std::{fs, path::Path};

fn grants() -> Vec<Grant> {
    ["stock", "unit"]
        .map(|name| Grant {
            path: name.into(),
            writable: false,
        })
        .into()
}

fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("stock"), "数量 10\r\n").unwrap();
    fs::write(dir.path().join("unit"), "本").unwrap();
    dir
}

fn open(dir: &Path) -> Workspace {
    Workspace::open_files(dir, grants()).unwrap()
}

fn change() -> [Replacement<'static>; 1] {
    [Replacement {
        byte: "数量 ".len(),
        expected: "10",
        text: "12",
    }]
}

#[test]
fn readers_receive_bytes_without_write_authority() {
    let dir = project();
    let root = dir.path();
    let w = open(root);
    let c = Cancellation::new();
    let source = w.copy_source("stock", &c).unwrap();
    assert_eq!(source.text(), "数量 10\r\n");
    assert_eq!(source.path(), "stock");
    assert_eq!(source.fingerprint(), w.fingerprint().unwrap());
    let copy = w.prepare_copy(&source, &change(), &c).unwrap();
    assert_eq!(copy, "数量 12\r\n");
    assert_eq!(w.read("stock").unwrap(), source.text());
    assert_eq!(
        w.plan_edit(&source, &change(), &c).unwrap_err(),
        Error::Denied
    );
    let write = Operation::Write {
        path: "stock".into(),
        text: copy,
    };
    assert_eq!(w.plan(write).unwrap_err(), Error::Denied);
    assert_eq!(fs::read_dir(root).unwrap().count(), 2);
}

#[test]
fn two_readers_reject_stale_sources_and_keep_the_editors_work() {
    for name in ["stock", "unit"] {
        let dir = project();
        let root = dir.path();
        let c = Cancellation::new();
        let a = open(root);
        let b = open(root);
        let first = a.copy_source("stock", &c).unwrap();
        let second = b.copy_source("stock", &c).unwrap();
        assert_eq!(b.prepare_copy(&first, &change(), &c), Err(Error::Denied));
        fs::write(root.join(name), "数量 15").unwrap();
        for (w, source) in [(&a, &first), (&b, &second)] {
            assert_eq!(w.prepare_copy(source, &change(), &c), Err(Error::Conflict));
        }
        assert_eq!(fs::read(root.join(name)).unwrap(), "数量 15".as_bytes());
        let fresh = b.copy_source("stock", &c).unwrap();
        let copy = b.prepare_copy(&fresh, &change(), &c);
        if name == "stock" {
            assert_eq!(copy, Err(Error::Conflict));
        } else {
            assert_eq!(copy.unwrap(), "数量 12\r\n");
        }
    }
}

#[test]
fn late_replacement_cannot_be_lost_when_retrieving_a_copy() {
    let dir = project();
    let root = dir.path();
    let w = open(root);
    let c = Cancellation::new();
    let source = w.copy_source("stock", &c).unwrap();
    let result = w.prepare_copy(&source, &change(), &c);
    fs::write(root.join("new"), "late").unwrap();
    fs::rename(root.join("new"), root.join("stock")).unwrap();
    let candidate = result.unwrap();
    assert_eq!(candidate, "数量 12\r\n");
    assert_eq!(source.text(), "数量 10\r\n");
    assert_eq!(fs::read(root.join("stock")).unwrap(), b"late");
    assert_eq!(w.prepare_copy(&source, &change(), &c), Err(Error::Conflict));
}

#[test]
fn no_writable_neighbor_unselected_path_or_over_budget_output() {
    let dir = project();
    let root = dir.path();
    let mut mixed = grants();
    mixed[1].writable = true;
    let c = Cancellation::new();
    let privileged = Workspace::open_files(root, mixed).unwrap();
    assert_eq!(
        privileged.copy_source("stock", &c).err(),
        Some(Error::Denied)
    );
    let source = privileged.edit_source("unit", &c).unwrap();
    assert_eq!(
        privileged.prepare_copy(
            &source,
            &[Replacement {
                byte: 0,
                expected: "本",
                text: "册"
            }],
            &c
        ),
        Err(Error::Denied)
    );
    let w = open(root);
    assert_eq!(w.copy_source("../outside", &c).err(), Some(Error::Denied));
    let source = w.copy_source("stock", &c).unwrap();
    let mut edits = change();
    let oversized = "a".repeat(256 * 1024);
    edits[0].text = &oversized;
    assert_eq!(w.prepare_copy(&source, &edits, &c), Err(Error::Limit));
    let mut misplaced = change();
    misplaced[0].byte = source.text().len() + 1;
    assert_eq!(w.prepare_copy(&source, &misplaced, &c), Err(Error::Denied));
    edits[0].text = "\0";
    assert_eq!(w.prepare_copy(&source, &edits, &c), Err(Error::Denied));
    assert_eq!(w.read("stock").unwrap(), source.text());
}

#[test]
fn cancelled_then_revoked_and_released() {
    let dir = project();
    let state = tempfile::tempdir().unwrap();
    let roots = WorkspaceRoots::initialize(dir.path(), state.path().join("private"), &[]).unwrap();
    let w = roots.workspace_files(grants()).unwrap();
    let c = Cancellation::new();
    let source = w.copy_source("stock", &c).unwrap();
    assert_eq!(
        w.prepare_copy(&source, &change(), &c).unwrap(),
        "数量 12\r\n"
    );
    c.cancel();
    assert_eq!(
        w.prepare_copy(&source, &change(), &c),
        Err(Error::Cancelled)
    );
    assert_eq!(w.copy_source("stock", &c).err(), Some(Error::Cancelled));
    roots.revoke();
    let active = Cancellation::new();
    assert_eq!(
        w.prepare_copy(&source, &change(), &active),
        Err(Error::Conflict)
    );
    drop(w);
    assert!(roots.try_release().is_ok());
    assert_eq!(
        fs::read_to_string(dir.path().join("stock")).unwrap(),
        "数量 10\r\n"
    );
}

#[test]
fn check_capability_requires_a_different_handle() {
    let dir = project();
    let cmd = loushang::hosting::Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: std::time::Duration::from_secs(1),
    };
    let w = Workspace::open(dir.path(), grants(), cmd).unwrap();
    assert_eq!(
        w.copy_source("stock", &Cancellation::new()).err(),
        Some(Error::Denied)
    );
}

#[test]
fn aggregate_budget_applies_after_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let full = "x".repeat(256 * 1024);
    let mut files = Vec::new();
    for n in 0..17 {
        let path = format!("item{n}");
        fs::write(dir.path().join(&path), if n == 0 { "" } else { &full }).unwrap();
        files.push(Grant {
            path,
            writable: false,
        });
    }
    let w = Workspace::open_files(dir.path(), files).unwrap();
    let c = Cancellation::new();
    let empty = w.copy_source("item0", &c).unwrap();
    let add = [Replacement {
        byte: 0,
        expected: "",
        text: "a",
    }];
    assert_eq!(w.prepare_copy(&empty, &add, &c), Err(Error::Limit));
    assert_eq!(w.read("item0").unwrap(), "");
    let first = w.copy_source("item1", &c).unwrap();
    let same_size = [Replacement {
        byte: 0,
        expected: "x",
        text: "y",
    }];
    let exact = w.prepare_copy(&first, &same_size, &c).unwrap();
    assert_eq!(exact.len(), full.len());
    assert!(exact.starts_with("yx"));
}

#[test]
fn identical_bytes_in_a_new_file_require_a_new_source() {
    let dir = project();
    let w = open(dir.path());
    let c = Cancellation::new();
    for name in ["stock", "unit"] {
        let source = w.copy_source("stock", &c).unwrap();
        let target = dir.path().join(name);
        let temp = dir.path().join("replacement");
        fs::write(&temp, fs::read(&target).unwrap()).unwrap();
        fs::rename(temp, target).unwrap();
        assert_eq!(w.prepare_copy(&source, &change(), &c), Err(Error::Conflict));
    }
}
