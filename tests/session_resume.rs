use loushang::harness::{Action::*, Binding, Disposition, Error, Session, SessionDirectory, State};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
fn home() -> (tempfile::TempDir, SessionDirectory, Session) {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let b = Binding {
        session: "memo".into(),
        workspace: "w".into(),
        product: "p".into(),
        model: "model".into(),
    };
    let s = Session::open(dir.path(), b).unwrap();
    let list = SessionDirectory::scan(dir.path()).unwrap();
    (dir, list, s)
}
#[test]
fn looking_does_not_block_a_writer_or_interrupt_a_newer_draft() {
    let (root, list, mut writer) = home();
    let first = list.summary("memo").unwrap();
    assert_eq!(
        list.prepare_resume(&first).unwrap().resume().err(),
        Some(Error::Busy)
    );
    let old = list.prepare_resume(&first).unwrap();
    writer
        .apply("request", Begin { prompt: "a".into() })
        .unwrap();
    drop(writer);
    let file = root.path().join("memo.json");
    let bytes = fs::read(&file).unwrap();
    assert_eq!(old.resume().err(), Some(Error::Stale));
    assert_eq!(fs::read(file).unwrap(), bytes);
    let current = list.summary("memo").unwrap();
    let prepared = list.prepare_resume(&current).unwrap();
    assert_eq!(prepared.snapshot().state(), &State::Running);
    let s = prepared.resume().unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(s.since(1).unwrap()[0].action, Interrupt);
    assert_eq!(list.prepare_resume(&current).err(), Some(Error::Stale));
    let idle = list.summary("memo").unwrap();
    drop(s);
    let s = list.prepare_resume(&idle).unwrap().resume().unwrap();
    assert!(s.since(idle.revision()).unwrap().is_empty());
}
#[test]
fn scan_identity_prevents_cross_project_use() {
    let (_a, one, _writer) = home();
    let (_b, two, _other) = home();
    let selected = one.summary("memo").unwrap();
    assert_eq!(two.prepare_resume(&selected).err(), Some(Error::Stale));
}
#[test]
fn never_recreates_missing_history_or_marker_or_follows_replacement() {
    for ext in ["json", "lock"] {
        for action in ["missing", "copy", "link", "changed"] {
            let (root, list, s) = home();
            let summary = list.summary("memo").unwrap();
            let chosen = list.prepare_resume(&summary).unwrap();
            drop(s);
            let file = root.path().join(format!("memo.{ext}"));
            let old = root.path().join("old");
            let mut expected = Error::Stale;
            if action == "changed" {
                if ext == "json" {
                    let mut bytes = fs::read(&file).unwrap();
                    bytes.push(b' ');
                    fs::write(&file, bytes).unwrap();
                } else {
                    fs::write(&file, b"x").unwrap();
                    expected = Error::Corrupt;
                }
            } else {
                fs::rename(&file, &old).unwrap();
                if action == "copy" {
                    fs::copy(&old, &file).unwrap();
                }
                if action == "link" {
                    symlink(&old, &file).unwrap();
                    expected = Error::Denied;
                }
            }
            let before = fs::read(&file).ok();
            assert_eq!(chosen.resume().err(), Some(expected), "{ext} {action}");
            assert_eq!(fs::read(file).ok(), before);
        }
    }
}
#[test]
fn both_files_lost_never_means_create() {
    let (root, list, s) = home();
    drop(s);
    let summary = list.summary("memo").unwrap();
    let selected = list.prepare_resume(&summary).unwrap();
    for file in ["memo.json", "memo.lock"] {
        fs::remove_file(root.path().join(file)).unwrap();
    }
    assert_eq!(selected.resume().err(), Some(Error::Stale));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}
#[test]
fn initialization_is_not_authorization_to_finish_a_marker() {
    let (root, list, s) = home();
    drop(s);
    let selected = list.summary("memo").unwrap();
    let marker = root.path().join("memo.lock");
    fs::write(&marker, b"").unwrap();
    assert_eq!(list.prepare_resume(&selected).err(), Some(Error::Stale));
    assert!(fs::read(&marker).unwrap().is_empty());
    fs::remove_file(&marker).unwrap();
    assert_eq!(list.prepare_resume(&selected).err(), Some(Error::Stale));
    assert!(!marker.exists());
}
#[test]
fn an_approval_is_never_reissued_and_original_reporting_survives() {
    for approved in [false, true] {
        let (_root, list, mut s) = home();
        s.apply(
            "first",
            Begin {
                prompt: "edit".into(),
            },
        )
        .unwrap();
        s.apply(
            "batch",
            Assistant {
                text: String::new(),
                calls: vec!["save".into()],
            },
        )
        .unwrap();
        s.apply(
            "proposal",
            Propose {
                call: "save".into(),
                version: "v".into(),
                summary: "update".into(),
                expires: 100,
            },
        )
        .unwrap();
        let decision = Decide {
            proposal: 3,
            approve: true,
            now: 1,
            version: "v".into(),
        };
        let owner = approved.then(|| {
            s.apply("yes", decision.clone()).unwrap();
            s.take_execution().unwrap()
        });
        let plan = list.prepare_resume(&list.summary("memo").unwrap()).unwrap();
        drop(s);
        let mut resumed = plan.resume().unwrap();
        assert_eq!(resumed.take_execution().err(), Some(Error::State));
        if let Some(owner) = owner {
            assert_eq!(resumed.state(), &State::Unresolved("save".into()));
            assert!(!resumed.apply("yes", decision).unwrap().permits_execution());
            drop(resumed);
            let unresolved = list.summary("memo").unwrap();
            resumed = list.prepare_resume(&unresolved).unwrap().resume().unwrap();
            assert!(resumed.since(unresolved.revision()).unwrap().is_empty());
            resumed
                .reconcile("resolved", &owner.confirm(Disposition::NotStarted))
                .unwrap();
        } else {
            assert!(resumed.apply("yes", decision).is_err());
        }
        assert_eq!(resumed.state(), &State::Idle);
    }
}

#[test]
fn lock_precedes_revision_check_and_is_held_until_drop() {
    let (dir, list, mut writer) = home();
    let v = list.summary("memo").unwrap();
    let plan = list.prepare_resume(&v).unwrap();
    writer.rename("new", 0, "current").unwrap();
    assert_eq!(plan.resume().err(), Some(Error::Busy));
    drop(writer);
    assert_eq!(list.prepare_resume(&v).err(), Some(Error::Stale));
    let v = list.summary("memo").unwrap();
    let both = [
        list.prepare_resume(&v).unwrap(),
        list.prepare_resume(&v).unwrap(),
    ];
    let go = std::sync::Barrier::new(2);
    let mut results = std::thread::scope(|scope| {
        both.map(|p| {
            scope.spawn(|| {
                go.wait();
                p.resume()
            })
        })
        .map(|t| t.join().unwrap())
    });
    results.sort_by_key(|r| r.is_err());
    let [first, second] = results;
    let writer = first.unwrap();
    assert_eq!(second.err(), Some(Error::Busy));
    assert_eq!(
        Session::open(dir.path(), v.binding().clone()).err(),
        Some(Error::Busy)
    );
    drop(writer);
    let reopened = list.prepare_resume(&v).unwrap().resume().unwrap();
    assert_eq!(reopened.title(), Some("current"));
}
#[test]
fn losing_directory_write_permission_never_interrupts_the_draft() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (dir, list, mut writer) = home();
    writer
        .apply(
            "go",
            Begin {
                prompt: "continue".into(),
            },
        )
        .unwrap();
    drop(writer);
    let plan = list.prepare_resume(&list.summary("memo").unwrap()).unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let denied = plan.resume().err();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(denied, Some(Error::Denied));
    assert_eq!(list.summary("memo").unwrap().state(), &State::Running);
}

#[test]
fn missing_or_replaced_root_cannot_redirect_takeover() {
    let (dir, list, s) = home();
    drop(s);
    let selected = list.summary("memo").unwrap();
    let absent = list.prepare_resume(&selected).unwrap();
    let replaced = list.prepare_resume(&selected).unwrap();
    let outer = tempfile::tempdir().unwrap();
    let original = outer.path().join("original");
    fs::rename(dir.path(), &original).unwrap();
    assert_eq!(absent.resume().err(), Some(Error::Denied));
    fs::create_dir(dir.path()).unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(replaced.resume().err(), Some(Error::Stale));
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
