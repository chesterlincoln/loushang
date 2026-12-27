use super::*;
use crate::hosting::{Command, Effect, Grant};
use std::{
    cell::RefCell,
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Sampled,
    Planned,
}
type Action = (Step, Box<dyn FnOnce()>);
thread_local! {
    static ACTION: RefCell<Option<Action>> = const { RefCell::new(None) };
}
fn schedule(step: Step, f: impl FnOnce() + 'static) {
    assert!(ACTION.replace(Some((step, Box::new(f)))).is_none());
}
pub(super) fn checkpoint(step: Step) {
    if let Some((at, f)) = ACTION.take() {
        if at == step {
            f()
        } else {
            ACTION.set(Some((at, f)))
        }
    }
}

fn fixture() -> (tempfile::TempDir, Workspace) {
    with_program("/usr/bin/cmp")
}
fn with_program(program: &str) -> (tempfile::TempDir, Workspace) {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("a"), "one\nuser\n").unwrap();
    fs::write(t.path().join("z"), "fixture").unwrap();
    let grants = ["a", "z"].map(|name| Grant {
        path: name.to_owned(),
        writable: name == "a",
    });
    let command = Command {
        argv: vec![program.to_owned(), "a".to_owned(), "z".to_owned()],
        timeout: Duration::from_secs(5),
    };
    let w = Workspace::open(t.path(), grants.into(), command).unwrap();
    (t, w)
}

fn edit() -> [Replacement<'static>; 1] {
    [Replacement {
        byte: 0,
        expected: "one",
        text: "two",
    }]
}

#[test]
fn cancel_while_sampling_or_before_delivery() {
    let (_root, w) = fixture();
    let c = Cancellation::new();
    let signal = c.clone();
    schedule(Step::Sampled, move || signal.cancel());
    assert_eq!(w.edit_source("a", &c).err(), Some(Error::Cancelled));
    let s = w.edit_source("a", &Cancellation::new()).unwrap();
    for when in [Step::Sampled, Step::Planned] {
        let c = Cancellation::new();
        let signal = c.clone();
        schedule(when, move || signal.cancel());
        assert_eq!(w.plan_edit(&s, &edit(), &c).err(), Some(Error::Cancelled));
        assert!(c.is_cancelled());
    }
    assert_eq!(w.fingerprint().unwrap(), s.fingerprint());
    assert!(w.plan_edit(&s, &edit(), &Cancellation::new()).is_ok());
}

#[test]
fn early_input_changes_before_sampling_the_last_file() {
    let (t, w) = fixture();
    let path = t.path().join("a");
    let c = Cancellation::new();
    // Trigger after the first file has been read but before reading z.
    schedule(Step::Sampled, move || {
        fs::write(path, "one\nexternal\n").unwrap()
    });
    let s = w.edit_source("a", &c).unwrap();
    assert!(ACTION.take().is_none());
    assert_eq!(s.text(), "one\nuser\n");
    assert_ne!(w.fingerprint().unwrap(), s.fingerprint());
    assert_eq!(w.plan_edit(&s, &edit(), &c).err(), Some(Error::Conflict));
    assert_eq!(w.read("a").unwrap(), "one\nexternal\n");
}

#[tokio::test]
async fn changes_during_planning_cannot_be_published() {
    for name in ["a", "z"] {
        let (t, mut w) = fixture();
        let path = t.path().join(name);
        let c = Cancellation::new();
        let s = w.edit_source("a", &c).unwrap();
        schedule(Step::Sampled, move || {
            std::thread::spawn(move || fs::write(path, "external"))
                .join()
                .unwrap()
                .unwrap()
        });
        let proposed = w.plan_edit(&s, &edit(), &c);
        assert!(ACTION.take().is_none());
        if name == "a" {
            // a was sampled already. The returned plan can be immediately
            // stale, but may never be rebuilt with the newer fingerprint.
            let plan = proposed.unwrap();
            assert_eq!(plan.fingerprint(), s.fingerprint());
            assert_eq!(w.execute(plan, &c).await, Err(Error::Conflict));
        } else {
            // z had not yet been read. Planning must reject the changed input.
            assert_eq!(proposed.err(), Some(Error::Conflict));
            assert_eq!(w.read("a").unwrap(), s.text());
        }
        assert_eq!(w.read(name).unwrap(), "external");
    }
}

#[test]
fn restored_bytes_do_not_override_a_changed_input_stamp() {
    let (t, w) = fixture();
    let c = Cancellation::new();
    let path = t.path().join("a");
    let s = w.edit_source("a", &c).unwrap();
    let original = path.metadata().unwrap();
    let started = Instant::now();
    // Avoid depending on two file writes being in different timestamp ticks.
    loop {
        fs::write(&path, "not the original").unwrap();
        fs::write(&path, s.text()).unwrap();
        let current = path.metadata().unwrap();
        assert_eq!(current.ino(), original.ino());
        if (current.ctime(), current.ctime_nsec()) != (original.ctime(), original.ctime_nsec()) {
            break;
        }
        assert!(started.elapsed() < Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(w.read("a").unwrap(), s.text());
    assert_eq!(w.plan_edit(&s, &edit(), &c).err(), Some(Error::Conflict));
}

#[tokio::test]
async fn pending_check_fences_an_edit_until_collected() {
    let c = Cancellation::new();
    // Use an absent executable: the slot is owned even when launch fails.
    let missing = "/usr/bin/loushang-host05-nonexistent";
    assert!(!Path::new(missing).exists());
    let (_t, mut w) = with_program(missing);
    let check = w
        .start_check(w.plan(Operation::Check).unwrap(), &c)
        .unwrap();
    let s = w.edit_source("a", &c).unwrap();
    let p = w.plan_edit(&s, &edit(), &c).unwrap();
    let cancelled = Cancellation::new();
    cancelled.cancel();
    assert_eq!(w.execute(p, &cancelled).await, Err(Error::Busy));
    assert_eq!(w.read("a").unwrap(), s.text());
    assert_eq!(w.finish_check(&check).await, Err(Error::Isolation));
    let p = w.plan_edit(&s, &edit(), &c).unwrap();
    assert!(matches!(w.execute(p, &c).await, Ok(Effect::Written { .. })));
}

#[tokio::test]
async fn cancellation_after_lock_and_failed_parent_sync() {
    let (_t, mut w) = fixture();
    let c = Cancellation::new();
    let s = w.edit_source("a", &c).unwrap();
    let p = w.plan_edit(&s, &edit(), &c).unwrap();
    {
        let exec = w.execute(p, &c);
        tokio::pin!(exec);
        tokio::select! {biased;
            result=&mut exec=>panic!("unexpected early result: {result:?}"),
            _=std::future::ready(())=>{}
        }
        c.cancel();
        assert_eq!(exec.await, Err(Error::Cancelled));
    }
    assert_eq!(w.fingerprint().unwrap(), s.fingerprint());
    let c = Cancellation::new();
    let p = w.plan_edit(&s, &edit(), &c).unwrap();
    assert!(matches!(w.execute(p, &c).await, Ok(Effect::Written { .. })));
    assert!(w.latest.get().is_some());
    let new = w.edit_source("a", &c).unwrap();
    let reverse = [Replacement {
        byte: 0,
        expected: "two",
        text: "one",
    }];
    let p = w.plan_edit(&new, &reverse, &c).unwrap();
    assert!(w.latest.get().is_some());
    assert_ne!(p.fingerprint(), s.fingerprint());
    w.fail_parent_sync = true;
    assert_eq!(w.execute(p, &c).await, Err(Error::Unknown));
    assert!(w.latest.get().is_none());
    assert_eq!(w.read("a").unwrap(), s.text());
    assert_eq!(w.plan_edit(&new, &reverse, &c).err(), Some(Error::Conflict));
}
#[test]
fn copy_only_preserves_a_late_editor_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a");
    fs::write(&path, "one\nuser\n").unwrap();
    let grant = Grant {
        path: "a".into(),
        writable: false,
    };
    let w = Workspace::open_files(dir.path(), vec![grant]).unwrap();
    let c = Cancellation::new();
    let source = w.copy_source("a", &c).unwrap();
    schedule(Step::Sampled, move || fs::write(path, "late").unwrap());
    let copy = w.prepare_copy(&source, &edit(), &c).unwrap();
    assert!(ACTION.take().is_none());
    assert_eq!(source.text(), "one\nuser\n");
    assert_eq!(copy, "two\nuser\n");
    assert_eq!(w.read("a").unwrap(), "late");
    assert_ne!(w.fingerprint().unwrap(), source.fingerprint());
}
