use super::*;
use std::{cell::Cell, fs, os::unix::fs::PermissionsExt};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Stage {
    Prepared,
    Published,
    Unlinked,
}
thread_local! {
    static STOP: Cell<Option<Stage>> = const { Cell::new(None) };
}
pub(super) fn fault(stage: Stage) -> Result<(), Error> {
    if STOP.get() == Some(stage) {
        STOP.set(None);
        return Err(Error::Io);
    }
    Ok(())
}

fn fixture() -> (
    tempfile::TempDir,
    SessionDirectory,
    SessionSummary,
    Checkpoint,
) {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut writer = SessionDirectory::scan(root.path())
        .unwrap()
        .create(Binding {
            session: "draft".into(),
            product: "notes".into(),
            model: "model".into(),
            workspace: "library".into(),
        })
        .unwrap();
    let mark = writer.create_inputs().unwrap().checkpoint();
    drop(writer);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("draft").unwrap();
    (root, dir, item, mark)
}

#[test]
fn interrupted_publication_does_not_remove_inputs_or_restart_history() {
    let (root, dir, item, mark) = fixture();
    STOP.set(Some(Stage::Prepared));
    assert_eq!(dir.retire(&item, "one", Some(&mark)), Err(Error::Io));
    assert!(dir.retirement("draft").unwrap().is_none());
    dir.preview(&item).unwrap();
    STOP.set(Some(Stage::Published));
    assert_eq!(dir.retire(&item, "one", Some(&mark)), Err(Error::Io));
    assert!(root.path().join("draft.inputs").exists());
    let now = SessionDirectory::scan(root.path()).unwrap();
    let receipt = now.retirement("draft").unwrap().unwrap();
    assert!(receipt.remaining_inputs);
    assert_eq!(receipt.selection, item.retirement_key(Some(&mark)));
    assert_eq!(dir.retire(&item, "one", Some(&mark)).unwrap(), receipt);
    assert!(!now.finish_retirement(&receipt).unwrap().remaining_inputs);
}

#[test]
fn every_finish_boundary_can_be_reconciled() {
    for stage in [Stage::Unlinked, Stage::Prepared, Stage::Published] {
        let (root, dir, item, mark) = fixture();
        let receipt = dir.retire(&item, "remove", Some(&mark)).unwrap();
        let name = root.path().join("draft.inputs");
        let original = fs::read(&name).unwrap();
        STOP.set(Some(stage));
        assert_eq!(dir.finish_retirement(&receipt), Err(Error::Io));
        assert!(!name.exists());
        let fresh = SessionDirectory::scan(root.path()).unwrap();
        assert_eq!(
            fresh.retirement("draft").unwrap().unwrap().remaining_inputs,
            stage != Stage::Published
        );
        let completed = fresh.finish_retirement(&receipt).unwrap();
        assert!(!completed.remaining_inputs);
        assert_eq!(dir.finish_retirement(&receipt).unwrap(), completed);
        // Even identical bytes do not justify deletion after the final receipt.
        fs::write(&name, &original).unwrap();
        fs::set_permissions(&name, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(fresh.finish_retirement(&receipt), Err(Error::Stale));
        assert_eq!(fs::read(&name).unwrap(), original);
    }
}

#[test]
fn cleanup_needs_the_original_source_and_an_exclusive_writer() {
    let (root, dir, item, mark) = fixture();
    let receipt = dir.retire(&item, "remove", Some(&mark)).unwrap();
    let guard = HeldLock::acquire(dir.marked("draft").unwrap()).unwrap();
    assert_eq!(dir.finish_retirement(&receipt), Err(Error::Busy));
    drop(guard);
    let (other, other_dir, _, _) = fixture();
    for name in ["draft.json", "draft.inputs"] {
        fs::copy(root.path().join(name), other.path().join(name)).unwrap();
    }
    assert_eq!(other_dir.finish_retirement(&receipt), Err(Error::Conflict));
    assert!(other.path().join("draft.inputs").exists());
    let mut changed = receipt.clone();
    changed.operation = "different".into();
    assert_eq!(dir.finish_retirement(&changed), Err(Error::Conflict));
    let path = root.path().join("draft.json");
    let mut saved: Tombstone = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    saved.record.queue = None;
    fs::write(path, serde_json::to_vec(&saved).unwrap()).unwrap();
    assert_eq!(dir.finish_retirement(&receipt), Err(Error::Corrupt));
    assert!(root.path().join("draft.inputs").exists());
}

#[test]
fn approved_plan_recovers_each_interruption_without_repeating_retirement() {
    use super::retention::{Block, Removal};
    for stage in [Stage::Unlinked, Stage::Prepared, Stage::Published] {
        let (root, source, target, queue) = fixture();
        let plan = Removal::plan(&target, "retire", Some(&queue)).unwrap();
        STOP.set(Some(Stage::Published));
        let failure = Err(Block::Storage(Error::Io));
        assert_eq!(plan.retire(&source, Some(&queue), |_| Ok(())), failure);
        assert!(root.path().join("draft.inputs").exists());
        let receipt = source.retirement("draft").unwrap().unwrap();
        drop(source);
        let current = SessionDirectory::scan(root.path()).unwrap();
        STOP.set(Some(stage));
        assert_eq!(plan.finish(&current, |_| Ok(())), failure);
        assert!(!root.path().join("draft.inputs").exists());
        drop(current);
        let fresh = SessionDirectory::scan(root.path()).unwrap();
        let closed = plan.finish(&fresh, |_| Ok(())).unwrap();
        assert!(!closed.remaining_inputs);
        assert_eq!(closed.transaction, receipt.transaction);
        assert_eq!(closed.selection, target.retirement_key(Some(&queue)));
    }
}
