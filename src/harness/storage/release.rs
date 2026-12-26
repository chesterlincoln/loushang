//! Keep passive copies of the successful acquisitions on this test thread.
//! Neither a sleep nor an actual fork from a multithreaded test is required.
use super::{File, admission};
use crate::harness::{Binding, Error, ForkPoint, Session, SessionDirectory};
use std::{cell::RefCell, fs, os::unix::fs::PermissionsExt};

thread_local! {
    static COPIES: RefCell<Option<Vec<File>>> = const { RefCell::new(None) };
}

pub(super) fn observe(file: &File) {
    COPIES.with_borrow_mut(|copies| {
        if let Some(copies) = copies {
            copies.push(file.try_clone().unwrap());
        }
    });
}

fn capture<T>(count: usize, f: impl FnOnce() -> T) -> (T, Vec<File>) {
    COPIES.set(Some(Vec::new()));
    let result = f();
    let copies = COPIES.take().unwrap();
    assert_eq!(copies.len(), count);
    (result, copies)
}

fn setup() -> (tempfile::TempDir, SessionDirectory, Binding) {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let binding = Binding {
        session: "plan".into(),
        product: "notes".into(),
        model: "local".into(),
        workspace: "lab".into(),
    };
    (root, dir, binding)
}

#[test]
fn idle_fork_duplicate_must_not_delay_transfer() {
    let (root, dir, b) = setup();
    let (mut writer, duplicates) = capture(2, || dir.create(b.clone()).unwrap());
    writer.rename("one", 0, "private").unwrap();
    let now = SessionDirectory::scan(root.path()).unwrap();
    let item = now.summary("plan").unwrap();
    for _ in 0..3 {
        assert_eq!(
            now.prepare_resume(&item).unwrap().resume().err(),
            Some(Error::Busy)
        );
    }
    drop(writer);
    let (new_writer, second) = capture(1, || now.prepare_resume(&item).unwrap().resume().unwrap());
    assert_eq!(new_writer.title(), Some("private"));
    drop(duplicates);
    assert_eq!(
        Session::open(root.path(), b.clone()).err(),
        Some(Error::Busy)
    );
    drop(new_writer);
    let reopened = Session::open(root.path(), b).unwrap();
    assert_eq!(reopened.title(), Some("private"));
    drop(second);
}

#[test]
fn stale_selection_and_failed_fork_release_all_locks() {
    let (root, dir, b) = setup();
    let mut writer = dir.create(b.clone()).unwrap();
    let now = SessionDirectory::scan(root.path()).unwrap();
    let stale = now.prepare_resume(&now.summary("plan").unwrap()).unwrap();
    writer.rename("one", 0, "private").unwrap();
    drop(writer);
    let (result, _old) = capture(1, || stale.resume());
    assert_eq!(result.err(), Some(Error::Stale));
    let item = now.summary("plan").unwrap();
    fs::write(root.path().join("kid.json"), b"occupied").unwrap();
    let (result, _failed) = capture(2, || now.fork(&item, ForkPoint::Tip, "kid"));
    assert_eq!(result.err(), Some(Error::Conflict));
    let (child, _both) = capture(3, || now.fork(&item, ForkPoint::Tip, "other").unwrap());
    let parent = Session::open(root.path(), b).unwrap();
    assert_eq!(parent.title(), Some("private"));
    let child_binding = child.binding().clone();
    assert_eq!(
        Session::open(root.path(), child_binding.clone()).err(),
        Some(Error::Busy)
    );
    drop(child);
    Session::open(root.path(), child_binding).unwrap();
}

#[test]
fn capacity_and_unwind_release_gate() {
    let (root, _, _) = setup();
    let dir = File::open(root.path()).unwrap();
    let (result, _capacity) = capture(1, || admission::reserve(&dir, 4097, |_| Ok(())));
    assert_eq!(result.err(), Some(Error::Capacity));
    let (result, _panic) = capture(1, || {
        std::panic::catch_unwind(|| admission::reserve(&dir, 1, |_| panic!("check interrupted")))
    });
    assert!(result.is_err());
    let _gate = admission::reserve(&dir, 1, |_| Ok(())).unwrap();
    assert_eq!(
        admission::reserve(&dir, 1, |_| Ok(())).err(),
        Some(Error::Busy)
    );
}

#[test]
fn failed_publication_still_excludes_until_abandoned() {
    let (root, _, b) = setup();
    let (mut disk, _copy) = capture(1, || super::Storage::open(root.path(), &b).unwrap());
    disk.fail_sync = true;
    assert!(matches!(disk.load(&b), Err(Error::Io)));
    assert_eq!(
        Session::open(root.path(), b.clone()).err(),
        Some(Error::Busy)
    );
    drop(disk);
    Session::open(root.path(), b).unwrap();
}
