use loushang::harness::{
    Binding, Error, ForkPoint, SessionDirectory,
    retention::{Block, Hold, Removal},
};
use std::{
    cell::Cell,
    fs::{self, File, Permissions},
    os::unix::fs::PermissionsExt,
};

fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn binding() -> Binding {
    Binding {
        session: "root".into(),
        product: "case".into(),
        workspace: "shop".into(),
        model: "local".into(),
    }
}

fn setup() -> (tempfile::TempDir, SessionDirectory, Removal) {
    let dir = home();
    drop(
        SessionDirectory::scan(dir.path())
            .unwrap()
            .create(binding())
            .unwrap(),
    );
    let selected = SessionDirectory::scan(dir.path()).unwrap();
    let plan = Removal::plan(&selected.summary("root").unwrap(), "one", None).unwrap();
    (dir, selected, plan)
}

fn free(_: &File) -> Result<(), Hold> {
    Ok(())
}

#[test]
fn every_hold_including_a_late_one_keeps_the_original() {
    let (dir, source, plan) = setup();
    plan.inspect(&source, None, free).unwrap();
    let log = dir.path().join("root.json");
    let before = fs::read(&log).unwrap();
    for reason in [Hold::InUse, Hold::Evidence, Hold::Denied, Hold::Unknown] {
        let polled = Cell::new(false);
        let now = |_: &File| {
            if polled.replace(true) {
                Err(reason)
            } else {
                Ok(())
            }
        };
        assert_eq!(plan.retire(&source, None, now), Err(Block::Held(reason)));
        assert_eq!(fs::read(&log).unwrap(), before);
    }
    assert!(source.retirement("root").unwrap().is_none());
}

#[test]
fn newly_created_unlisted_branch_protects_original() {
    let (_dir, source, plan) = setup();
    plan.inspect(&source, None, free).unwrap();
    drop(
        source
            .fork(&source.summary("root").unwrap(), ForkPoint::Tip, "child")
            .unwrap(),
    );
    assert_eq!(source.ids(), ["root"]);
    assert_eq!(plan.retire(&source, None, free), Err(Block::Descendant));
    assert!(source.retirement("root").unwrap().is_none());
}

#[test]
fn a_live_writer_or_changed_revision_blocks_commit() {
    let (dir, source, plan) = setup();
    let mut writer = source
        .prepare_resume(&source.summary("root").unwrap())
        .unwrap()
        .resume()
        .unwrap();
    assert_eq!(
        plan.inspect(&source, None, free),
        Err(Block::Storage(Error::Busy))
    );
    assert_eq!(
        plan.retire(&source, None, free),
        Err(Block::Storage(Error::Busy))
    );
    writer.rename("rename", 0, "保留该单").unwrap();
    drop(writer);
    assert_eq!(
        plan.retire(&source, None, free),
        Err(Block::Storage(Error::Stale))
    );
    assert_eq!(
        SessionDirectory::scan(dir.path())
            .unwrap()
            .summary("root")
            .unwrap()
            .title(),
        Some("保留该单")
    );
}

#[test]
fn a_gap_is_not_evidence_of_no_references() {
    let (dir, source, plan) = setup();
    fs::write(dir.path().join("unknown.json"), b"partial").unwrap();
    assert!(matches!(
        plan.retire(&source, None, free),
        Err(Block::Storage(_))
    ));
    assert!(source.retirement("root").unwrap().is_none());
}

#[test]
fn resume_only_the_original_cleanup_and_never_a_different_operation() {
    let dir = home();
    let mut writer = SessionDirectory::scan(dir.path())
        .unwrap()
        .create(binding())
        .unwrap();
    let queue = writer.create_inputs().unwrap().checkpoint();
    drop(writer);
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let selected = source.summary("root").unwrap();
    let plan = Removal::plan(&selected, "request", Some(&queue)).unwrap();
    let wrong = Removal::plan(&selected, "other", Some(&queue)).unwrap();
    let unapproved = Removal::plan(&selected, "request", None).unwrap();
    assert_eq!(
        unapproved.retire(&source, Some(&queue), free),
        Err(Block::Storage(Error::Stale))
    );
    assert_eq!(
        plan.retire(&source, None, free),
        Err(Block::Storage(Error::Stale))
    );
    assert!(
        plan.retire(&source, Some(&queue), free)
            .unwrap()
            .remaining_inputs
    );
    drop(source);
    let reopened = SessionDirectory::scan(dir.path()).unwrap();
    assert_eq!(
        wrong.finish(&reopened, free),
        Err(Block::Storage(Error::Conflict))
    );
    assert_eq!(
        plan.finish(&reopened, |_| Err(Hold::Evidence)),
        Err(Block::Held(Hold::Evidence))
    );
    assert!(dir.path().join("root.inputs").exists());
    let done = plan.finish(&reopened, free).unwrap();
    assert!(!done.remaining_inputs);
    assert!(!dir.path().join("root.inputs").exists());
    assert_eq!(plan.finish(&reopened, free), Ok(done));
    assert!(reopened.create(binding()).is_err());
}

#[test]
fn same_binding_and_selection_still_require_the_registered_source() {
    use std::os::unix::fs::MetadataExt;
    let (original, source, plan) = setup();
    let (other, second, copy) = setup();
    assert_eq!(plan.selection, copy.selection);
    let pinned = File::open(original.path()).unwrap();
    let authorized = |file: &File| {
        let a = pinned.metadata().unwrap();
        let b = file.metadata().unwrap();
        if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
            return Err(Hold::Denied);
        }
        Ok(())
    };
    assert_eq!(
        plan.retire(&second, None, authorized),
        Err(Block::Held(Hold::Denied))
    );
    plan.retire(&source, None, authorized).unwrap();
    assert_eq!(
        plan.finish(&second, authorized),
        Err(Block::Held(Hold::Denied))
    );
    assert_eq!(second.summary("root").unwrap().revision(), 0);
    assert!(other.path().join("root.json").exists());
}

#[test]
fn a_larger_receipt_does_not_prevent_cleanup_at_the_source_limit() {
    let dir = home();
    let mut writer = SessionDirectory::scan(dir.path())
        .unwrap()
        .create(binding())
        .unwrap();
    let checkpoint = writer.create_inputs().unwrap().checkpoint();
    drop(writer);
    let mut other = binding();
    other.session = "sibling".into();
    drop(
        SessionDirectory::scan(dir.path())
            .unwrap()
            .create(other)
            .unwrap(),
    );
    let log = dir.path().join("root.json");
    let before = fs::metadata(&log).unwrap().len() as usize;
    let neighbor = dir.path().join("sibling.json");
    let mut padded = fs::read(&neighbor).unwrap();
    padded.resize(32 * 1024 * 1024 - before, b' ');
    fs::write(&neighbor, padded).unwrap();
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let target = source.summary("root").unwrap();
    let plan = Removal::plan(&target, "purge", Some(&checkpoint)).unwrap();
    assert!(
        plan.retire(&source, Some(&checkpoint), free)
            .unwrap()
            .remaining_inputs
    );
    assert!(fs::metadata(&log).unwrap().len() as usize > before);
    drop(source);
    let reopened = SessionDirectory::scan(dir.path()).unwrap();
    assert!(!plan.finish(&reopened, free).unwrap().remaining_inputs);
    assert!(!dir.path().join("root.inputs").exists());
    assert!(reopened.summary("sibling").is_ok());
}

#[test]
fn a_retired_intermediate_does_not_hide_a_live_grandchild() {
    let (home, source, plan) = setup();
    let parent = source.summary("root").unwrap();
    drop(source.fork(&parent, ForkPoint::Tip, "child").unwrap());
    let next = SessionDirectory::scan(home.path()).unwrap();
    let child = next.summary("child").unwrap();
    drop(next.fork(&child, ForkPoint::Tip, "leaf").unwrap());
    // A legacy source may already have retired the intermediate history.
    next.retire(&child, "past", None).unwrap();
    assert_eq!(plan.inspect(&source, None, free), Err(Block::Descendant));
    assert_eq!(plan.retire(&source, None, free), Err(Block::Descendant));
    source.preview(&parent).unwrap();
}

#[test]
fn no_branch_can_enter_between_last_check_and_publication() {
    use std::{sync::mpsc, thread, time::Duration};
    let (dir, source, plan) = setup();
    let competing = SessionDirectory::scan(dir.path()).unwrap();
    let parent = competing.summary("root").unwrap();
    let (gate, ready) = mpsc::sync_channel(0);
    let (done, release) = mpsc::sync_channel(0);
    let timeout = Duration::from_secs(5);
    let first = Cell::new(true);
    let stop_at_last_check = |_: &File| {
        if !first.replace(false) {
            gate.send(()).unwrap();
            release.recv_timeout(timeout).unwrap();
        }
        Ok(())
    };
    thread::scope(|scope| {
        scope.spawn(move || {
            ready.recv_timeout(timeout).unwrap();
            let result = competing.fork(&parent, ForkPoint::Tip, "late");
            assert!(matches!(result, Err(Error::Busy)));
            done.send(()).unwrap();
        });
        plan.retire(&source, None, stop_at_last_check).unwrap();
    });
    assert!(!dir.path().join("late.lock").exists());
    assert!(!dir.path().join("late.json").exists());
}

#[test]
fn new_cleanup_stops_at_257_but_old_queue_can_still_be_reconciled() {
    let dir = home();
    let start = SessionDirectory::scan(dir.path()).unwrap();
    let mut owner = start.create(binding()).unwrap();
    let queue = owner.create_inputs().unwrap().checkpoint();
    drop(owner);
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let item = source.summary("root").unwrap();
    let old = Removal::plan(&item, "previous", Some(&queue)).unwrap();
    old.retire(&source, Some(&queue), free).unwrap();
    for n in 1..=255 {
        let next = Binding {
            session: format!("other{n}"),
            ..binding()
        };
        drop(source.create(next).unwrap());
    }
    let full = SessionDirectory::scan(dir.path()).unwrap();
    assert_eq!(full.ids().len(), 256);
    let target = full.summary("other7").unwrap();
    let new = Removal::plan(&target, "new", None).unwrap();
    new.inspect(&full, None, free).unwrap();
    let last = Binding {
        session: "last".into(),
        ..binding()
    };
    drop(full.create(last).unwrap());
    let current = SessionDirectory::scan(dir.path()).unwrap();
    assert_eq!(current.ids().len(), 257);
    assert_eq!(
        new.retire(&current, None, free),
        Err(Block::Storage(Error::Capacity))
    );
    full.preview(&target).unwrap();
    assert!(!old.finish(&current, free).unwrap().remaining_inputs);
    assert!(!dir.path().join("root.inputs").exists());
}
