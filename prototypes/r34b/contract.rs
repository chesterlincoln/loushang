use loushang::harness::custody::lab::{Lab, Route};
use loushang::harness::{
    Disposition::*,
    Error,
    execution_audit::{SessionRecord::*, Status::*},
};
use std::fs::{self, File};
use std::path::Path;

fn owner(root: &Path) -> File {
    File::open(root.join("owner")).unwrap()
}

#[test]
fn finished_cannot_release_or_sign_before_cleanup() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let live = Lab::approve(root, Route::Archive).unwrap();
    let id = live.id().to_owned();
    live.dispatch().unwrap();
    let lab = Lab::open(root).unwrap();
    lab.tick().unwrap();
    let report = lab.observer().lookup(&id).unwrap();
    assert_eq!(report.execution.executor, AwaitingCleanup(Succeeded));
    assert_eq!(report.execution.session, Approved);
    let worker = lab.executor(owner(root)).unwrap();
    assert_eq!(worker.settle(&id), Err(Error::State));
    assert_eq!(lab.observer().lookup(&id).unwrap(), report);
    assert_eq!(report.receipt, None);
}

#[test]
fn dispatch_fence_is_inconclusive_even_after_a_note() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let live = Lab::approve(root, Route::NoReply).unwrap();
    let id = live.id().to_owned();
    assert!(matches!(Lab::open(root), Err(Error::Busy)));
    live.dispatch().unwrap();
    let lab = Lab::open(root).unwrap();
    lab.note().unwrap();
    let report = lab.observer().lookup(&id).unwrap();
    assert_eq!(report.execution.executor, Dispatched);
    assert_eq!(report.execution.session, Interrupted { noted: true });
    assert_eq!(lab.tick(), Err(Error::State));
    assert_eq!(
        lab.executor(owner(root)).unwrap().settle(&id),
        Err(Error::State)
    );
    assert_eq!(lab.observer().lookup(&id).unwrap(), report);
    drop(lab);
    assert!(matches!(
        Lab::approve(root, Route::Archive),
        Err(Error::Conflict)
    ));
}

#[test]
fn revocation_and_explicit_refusal_both_require_cleanup() {
    for blocked in [true, false] {
        let home = tempfile::tempdir().unwrap();
        let root = home.path();
        let live = Lab::approve(root, Route::Rejected).unwrap();
        let id = live.id().to_owned();
        if blocked {
            live.revoke().unwrap();
            assert_eq!(live.dispatch(), Err(Error::Denied));
        } else {
            live.dispatch().unwrap();
        }
        let lab = Lab::open(root).unwrap();
        if blocked {
            assert_eq!(
                lab.observer().lookup(&id).unwrap().execution.executor,
                Reserved
            );
            lab.tick().unwrap();
        }
        let worker = lab.executor(owner(root)).unwrap();
        assert_eq!(worker.settle(&id), Err(Error::State));
        lab.tick().unwrap();
        assert_eq!(worker.settle(&id), Ok(6));
        let report = lab.observer().lookup(&id).unwrap();
        assert_eq!(report.execution.session, Settled(NotStarted));
        assert_eq!(report.execution.executor, ConfirmedCleanup(NotStarted));
    }
}

fn clean(root: &Path, route: Route) -> (Lab, String) {
    let live = Lab::approve(root, route).unwrap();
    let id = live.id().to_owned();
    live.dispatch().unwrap();
    let lab = Lab::open(root).unwrap();
    lab.tick().unwrap();
    lab.tick().unwrap();
    (lab, id)
}

#[test]
fn only_the_original_worker_can_sign_and_access_can_expire() {
    let home = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let root = home.path();
    let (lab, id) = clean(root, Route::Failed);
    let (_other, second) = clean(other.path(), Route::Failed);
    assert!(matches!(
        lab.executor(owner(other.path())),
        Err(Error::Denied)
    ));
    let worker = lab.executor(owner(root)).unwrap();
    assert_eq!(worker.settle(&second), Err(Error::Stale));
    let observer = lab.observer();
    lab.revoke_executor().unwrap();
    assert_eq!(worker.settle(&id), Err(Error::Denied));
    assert_eq!(observer.lookup(&id).unwrap().receipt, None);
    lab.withdraw_read().unwrap();
    assert_eq!(observer.lookup(&id), Err(Error::Denied));
    assert_eq!(observer.lookup("missing"), Err(Error::Denied));
}

#[test]
fn original_objects_are_required_even_with_identical_bytes() {
    for name in [
        "sessions",
        "project",
        "depot",
        "sessions/box.lock",
        "depot/claim",
        "owner",
    ] {
        let home = tempfile::tempdir().unwrap();
        let root = home.path();
        let (lab, id) = clean(root, Route::Archive);
        let worker = lab.executor(owner(root)).unwrap();
        let path = root.join(name);
        let old = root.join("saved");
        fs::rename(&path, &old).unwrap();
        assert!(worker.settle(&id).is_err());
        assert!(
            std::process::Command::new("cp")
                .arg("-a")
                .arg(&old)
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        assert!(matches!(
            worker.settle(&id),
            Err(Error::Stale | Error::Denied)
        ));
        assert!(lab.observer().lookup(&id).is_err());
        fs::rename(&path, root.join("copy")).unwrap();
        fs::rename(&old, &path).unwrap();
        assert_eq!(lab.observer().lookup(&id).unwrap().receipt, None);
        assert_eq!(worker.settle(&id), Ok(6));
    }
}

#[test]
fn online_result_is_not_signed_again() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let live = Lab::approve(root, Route::Online).unwrap();
    let id = live.id().to_owned();
    live.dispatch().unwrap();
    let lab = Lab::open(root).unwrap();
    let before = lab.observer().lookup(&id).unwrap();
    assert_eq!(before.receipt, Some(5));
    assert_eq!(before.execution.session, Online { failed: false });
    assert_eq!(lab.executor(owner(root)).unwrap().settle(&id), Ok(5));
    assert_eq!(lab.observer().lookup(&id).unwrap(), before);
}

#[test]
fn head_mismatch_or_unexpected_queue_keeps_the_duty() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let (lab, id) = clean(root, Route::Cancelled);
    let worker = lab.executor(owner(root)).unwrap();
    let path = root.join("sessions/box.json");
    let old = fs::read(&path).unwrap();
    lab.note().unwrap();
    let current = fs::read(&path).unwrap();
    fs::write(&path, old).unwrap();
    assert_eq!(worker.settle(&id), Err(Error::Stale));
    fs::write(&path, current).unwrap();
    let queue = root.join("sessions/box.inputs");
    fs::write(&queue, b"unexpected").unwrap();
    assert_eq!(worker.settle(&id), Err(Error::Stale));
    fs::remove_file(queue).unwrap();
    assert_eq!(worker.settle(&id), Ok(7));
    assert_eq!(
        lab.observer().lookup(&id).unwrap().execution.session,
        Settled(Cancelled)
    );
}

#[test]
fn altered_original_or_missing_registry_blocks_delivery() {
    for name in ["depot/claim", "book"] {
        let home = tempfile::tempdir().unwrap();
        let root = home.path();
        let live = Lab::approve(root, Route::Archive).unwrap();
        let id = live.id().to_owned();
        let path = root.join(name);
        let old = fs::read(&path).unwrap();
        if name == "book" {
            fs::rename(&path, root.join("saved")).unwrap();
            assert_eq!(live.dispatch(), Err(Error::Io));
            fs::rename(root.join("saved"), &path).unwrap();
        } else {
            let text = std::str::from_utf8(&old)
                .unwrap()
                .replace("Reserved", "Started");
            fs::write(&path, text).unwrap();
            assert_eq!(live.dispatch(), Err(Error::Stale));
            fs::write(&path, old).unwrap();
        }
        let lab = Lab::open(root).unwrap();
        assert_eq!(
            lab.observer().lookup(&id).unwrap().execution.executor,
            Reserved
        );
    }
}

// This test binary is also the short-lived writer and later the executor.
// Direct process exit deliberately skips Rust destructors and caller replies.
fn child(root: &Path, cut: &str) -> ! {
    let caller = root.join("caller-id");
    if cut == "lost" {
        let lab = Lab::open(root).unwrap();
        let id = fs::read_to_string(caller).unwrap();
        let worker = lab.executor(owner(root)).unwrap();
        assert_eq!(worker.settle(&id), Ok(6));
    } else {
        let route = if cut == "fence" {
            Route::NoReply
        } else {
            Route::Archive
        };
        let live = Lab::approve(root, route).unwrap();
        fs::write(caller, live.id()).unwrap();
        if cut == "reserved" {
            std::process::exit(73);
        }
        live.dispatch().unwrap();
    }
    std::process::exit(73)
}

fn restart(root: &Path, cut: &str) {
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "restart_before_after_and_after_lost_reply"])
        .env_clear()
        .env("LOUSHANG_R34B_HOME", root)
        .env("LOUSHANG_R34B_CUT", cut)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(73));
}

#[test]
fn restart_before_after_and_after_lost_reply() {
    if let Ok(cut) = std::env::var("LOUSHANG_R34B_CUT") {
        child(
            Path::new(&std::env::var_os("LOUSHANG_R34B_HOME").unwrap()),
            &cut,
        );
    }
    for (cut, stage) in [
        ("reserved", Reserved),
        ("fence", Dispatched),
        ("start", Started),
    ] {
        let home = tempfile::tempdir().unwrap();
        let root = home.path();
        restart(root, cut);
        let id = fs::read_to_string(root.join("caller-id")).unwrap();
        let lab = Lab::open(root).unwrap();
        let report = lab.observer().lookup(&id).unwrap();
        assert_eq!(report.execution.executor, stage);
        assert_eq!(report.execution.session, Approved);
        assert_eq!(
            lab.executor(owner(root)).unwrap().settle(&id),
            Err(Error::State)
        );
        if cut == "fence" {
            assert_eq!(lab.tick(), Err(Error::State));
            assert_eq!(lab.observer().lookup(&id).unwrap(), report);
            continue;
        }
        lab.tick().unwrap();
        lab.tick().unwrap();
        drop(lab);
        restart(root, "lost");
        let lab = Lab::open(root).unwrap();
        let evidence = lab.observer().lookup(&id).unwrap();
        let outcome = if cut == "reserved" {
            NotStarted
        } else {
            Succeeded
        };
        assert_eq!(evidence.execution.session, Settled(outcome));
        assert_eq!(evidence.receipt, Some(6));
        let log = root.join("sessions/box.json");
        let before = fs::read(&log).unwrap();
        assert_eq!(lab.executor(owner(root)).unwrap().settle(&id), Ok(6));
        assert_eq!(fs::read(&log).unwrap(), before);
    }
}

#[test]
fn visible_settlement_without_independent_receipt_stays_blocked() {
    let home = tempfile::tempdir().unwrap();
    let root = home.path();
    let (lab, id) = clean(root, Route::Failed);
    let worker = lab.executor(owner(root)).unwrap();
    let book = root.join("book");
    let pending = fs::read(&book).unwrap();
    assert_eq!(worker.settle(&id), Ok(6));
    let committed = fs::read(&book).unwrap();
    let history = root.join("sessions/box.json");
    let log = fs::read(&history).unwrap();
    // Model losing only the independent receipt after the history commit.
    fs::write(&book, pending).unwrap();
    assert_eq!(lab.observer().lookup(&id), Err(Error::Stale));
    assert_eq!(worker.settle(&id), Err(Error::Stale));
    assert_eq!(fs::read(&history).unwrap(), log);
    fs::write(&book, committed).unwrap();
    assert_eq!(worker.settle(&id), Ok(6));
    assert_eq!(
        lab.observer().lookup(&id).unwrap().execution.session,
        Settled(Failed)
    );
}
