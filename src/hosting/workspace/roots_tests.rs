use super::*;
use crate::hosting::trials::{self, Event};
use rustix::io::Errno;
use std::{fs, sync::mpsc, time::Duration};

fn resources() -> (tempfile::TempDir, WorkspaceRoots, Workspace) {
    let d = tempfile::tempdir().unwrap();
    let project = d.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("data"), "ordinary").unwrap();
    let roots = WorkspaceRoots::initialize(&project, d.path().join("private"), &[]).unwrap();
    let w = roots
        .workspace(
            vec![Grant {
                path: "data".into(),
                writable: false,
            }],
            Command {
                argv: vec!["/usr/bin/sleep".into(), "15".into()],
                timeout: Duration::from_secs(20),
            },
        )
        .unwrap();
    (d, roots, w)
}
#[test]
fn allocation_failure_is_operational() {
    for e in [
        Errno::NOSPC,
        Errno::DQUOT,
        Errno::NOSYS,
        Errno::NOTSUP,
        Errno::INVAL,
        Errno::ROFS,
    ] {
        assert_eq!(path_error(e), Error::Io);
    }
    assert_eq!(path_error(Errno::ACCESS), Error::Denied);
    assert_eq!(path_error(Errno::AGAIN), Error::Conflict);
}
#[test]
fn second_mkdir_preserves_history_and_reports_progress() {
    for cause in [Errno::NOSPC, Errno::DQUOT] {
        let (d, _r, _w) = resources();
        let p = d.path();
        let private = p.join("private");
        fs::write(private.join("old.json"), "intact").unwrap();
        let target = p.join("work/later");
        let problem = initialize_with(&p.join("project"), &target, &[&private], |fd, name, i| {
            if i == 1 {
                Err(cause)
            } else {
                mkdirat(fd, name, Mode::RWXU)
            }
        })
        .err()
        .unwrap();
        assert_eq!(
            (problem.reason, problem.created, problem.planned),
            (Error::Io, 1, 2)
        );
        assert!(!format!("{problem:?}").contains("work"));
        assert!(p.join("work").is_dir());
        assert_eq!(fs::read_dir(p.join("work")).unwrap().count(), 0);
        assert_eq!(
            fs::read_to_string(private.join("old.json")).unwrap(),
            "intact"
        );
    }
}
#[test]
fn policy_checks_mount_identity_system_path_and_owner() {
    let project = Path::new("/fixture");
    let reject = |s: &str, dev, mnt| overlaps(project, (1, 2), 10, Path::new(s), (dev, 3), mnt);
    assert!(reject("/usr/cache", 2, 3));
    assert!(reject("/other", 1, 11));
    assert!(!reject("/usr-source", 1, 10));
    assert!(!is_private(true, 1, 2, 0o700));
    assert!(!is_private(true, 1, 1, 0o2700));
}
#[test]
fn revoke_at_acceptance_does_not_dispatch() {
    let (_d, r, mut w) = resources();
    let plan = w.plan(Operation::Check).unwrap();
    trials::install(Some(Box::new(|_| false)));
    let c = Cancellation::new();
    let result = w.accept(plan, &c, || r.revoke());
    assert!(matches!(result, Err(Error::Conflict)));
    assert!(trials::take().is_some());
    assert!(w.pending_check().is_none());
}
#[tokio::test]
async fn revoke_during_execution_stops_and_reaps() {
    stop_during_check(false).await;
}
#[tokio::test]
async fn root_failure_stops_running_check_before_rebind() {
    stop_during_check(true).await;
}
async fn stop_during_check(fault: bool) {
    let (_d, r, mut w) = resources();
    let (tx, rx) = mpsc::sync_channel(1);
    let (resume, wait) = mpsc::channel();
    let mut first = true;
    trials::install(Some(Box::new(move |event| {
        if matches!(event, Event::Executing(..)) && first {
            first = false;
            tx.send(()).unwrap();
            wait.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        false
    })));
    let check = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    if fault {
        fail_second_open(r.project_path().unwrap());
        assert_eq!(w.read("data"), Err(Error::Io));
        trials::on_reopen(None);
    } else {
        r.revoke();
    }
    let (e, r) = r.try_release().err().unwrap();
    assert_eq!(e, Error::Busy);
    assert_eq!(w.read("data"), Err(Error::Conflict));
    resume.send(()).unwrap();
    assert!(matches!(
        w.finish_check(&check).await,
        Ok(Effect::Checked {
            status: Status::Cancelled,
            ..
        })
    ));
    assert!(w.pending_check().is_none());
    drop(w);
    assert!(r.try_release().is_ok());
}
#[tokio::test]
async fn stop_at_final_permission_does_not_release_the_shell() {
    let (_d, r, mut w) = resources();
    let stop = r.clone();
    let (tx, rx) = mpsc::channel();
    trials::install(Some(Box::new(move |event| {
        if matches!(event, Event::PinnedInit(..)) {
            stop.revoke();
            tx.send("stopped").unwrap();
        }
        if matches!(event, Event::Executing(..)) {
            tx.send("unexpected start").unwrap();
        }
        false
    })));
    let check = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    assert_eq!(w.finish_check(&check).await, Err(Error::Cancelled));
    assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), "stopped");
    assert!(rx.try_recv().is_err());
    drop(w);
    expect_worker_release(r);
}

// The worker's test hook also owns a reference until its thread exits.
fn expect_worker_release(mut owner: WorkspaceRoots) {
    for _ in 0..200 {
        match owner.try_release() {
            Ok(()) => return,
            Err((Error::Busy, next)) => owner = next,
            _ => panic!("lost stop"),
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("worker did not exit");
}
#[test]
fn uncollected_check_cannot_report_successful_release() {
    let (_d, r, mut w) = resources();
    let _h = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    drop(w);
    let mut owner = r;
    for _ in 0..300 {
        match owner.try_release() {
            Err((Error::Unknown, _)) => return,
            Err((Error::Busy, next)) => owner = next,
            Ok(()) | Err(_) => panic!("unclaimed completion accepted"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("worker did not exit");
}
#[tokio::test]
async fn revoke_while_write_is_suspended_keeps_the_original() {
    let (d, r, _w) = resources();
    let mut w = r
        .workspace(
            vec![Grant {
                path: "data".into(),
                writable: true,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(1),
            },
        )
        .unwrap();
    let plan = w
        .plan(Operation::Write {
            path: "data".into(),
            text: "changed".into(),
        })
        .unwrap();
    let c = Cancellation::new();
    let exec = w.execute(plan, &c);
    tokio::pin!(exec);
    tokio::select! {biased;
        result=&mut exec=>panic!("early return {result:?}"),
        _=std::future::ready(())=>{}
    }
    r.revoke();
    assert_eq!(exec.await, Err(Error::Conflict));
    let path = d.path().join("project/data");
    assert_eq!(fs::read_to_string(&path).unwrap(), "ordinary");
    assert!(File::open(path).unwrap().try_lock().is_ok());
}
#[tokio::test]
async fn uncertain_publication_keeps_the_intent_unresolved() {
    for code in [Errno::IO, Errno::INTR] {
        let (d, r, w) = resources();
        let path = d.path().join("project/data");
        let stage = d.path().join("project/staged");
        fs::write(&stage, "new").unwrap();
        let mut calls = 0;
        let result = w.replace(|| {
            calls += 1;
            fs::rename(&stage, &path)?;
            Err(code.into())
        });
        assert_eq!(calls, 1);
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(result, Err(Error::Unknown));
        drop(w);
        assert!(r.try_release().is_ok());
    }
}
#[tokio::test]
async fn publication_and_revocation_have_a_single_order() {
    for mode in 0..3 {
        let (d, r, _w) = resources();
        let mut w = r
            .workspace(
                vec![Grant {
                    path: "data".into(),
                    writable: true,
                }],
                Command {
                    argv: vec!["/usr/bin/true".into()],
                    timeout: Duration::from_secs(1),
                },
            )
            .unwrap();
        let plan = w
            .plan(Operation::Write {
                path: "data".into(),
                text: "new".into(),
            })
            .unwrap();
        let stop = r.clone();
        let (tx, rx) = mpsc::channel();
        trials::install(Some(Box::new(move |event| {
            match event {
                Event::BeforeReplace if mode == 0 => stop.revoke(),
                Event::RejectReplace if mode == 1 => return true,
                Event::Replaced => {
                    tx.send(()).unwrap();
                    return true;
                }
                _ => {}
            }
            false
        })));
        let expected = [Error::Conflict, Error::Io, Error::Unknown][mode];
        assert_eq!(w.execute(plan, &Cancellation::new()).await, Err(expected));
        drop(trials::take());
        assert_eq!(rx.try_iter().count(), usize::from(mode == 2));
        let project = d.path().join("project");
        assert_eq!(fs::read_dir(&project).unwrap().count(), 1);
        assert_eq!(
            fs::read_to_string(project.join("data")).unwrap(),
            if mode == 2 { "new" } else { "ordinary" }
        );
        assert!(File::open(project.join("data")).unwrap().try_lock().is_ok());
    }
}

#[test]
fn created_then_rejected_and_competing_creation_are_separate() {
    for other in [true, false] {
        let (d, _r, _w) = resources();
        let project = d.path().join("project");
        let path = d.path().join("created");
        let e = initialize_with(&project, &path.join("later"), &[], |fd, n, _| {
            if other {
                mkdirat(fd, n, Mode::RWXU)?;
                mkdirat(fd, n, Mode::RWXU)
            } else {
                mkdirat(fd, n, Mode::RUSR | Mode::XUSR)
            }
        })
        .err()
        .unwrap();
        assert_eq!(
            (e.reason, e.created, e.planned),
            if other {
                (Error::Conflict, 0, 2)
            } else {
                (Error::Denied, 1, 2)
            }
        );
        assert!(path.is_dir());
        assert!(!path.join("later").exists());
        fs::set_permissions(path, Permissions::from_mode(0o700)).unwrap();
    }
}

#[tokio::test]
async fn repeated_collection_and_shutdown_cannot_erase_cleanup_debt() {
    let (_d, mut roots, _sleep) = resources();
    drop(_sleep);
    let mut w = roots
        .workspace(
            vec![Grant {
                path: "data".into(),
                writable: false,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(3),
            },
        )
        .unwrap();
    assert_eq!(roots.retry_cleanup(), Err(Error::Denied));
    let (tx, rx) = mpsc::channel();
    trials::install(Some(Box::new(move |event| {
        if let Event::Remove(path) = event {
            tx.send(path).unwrap();
            return true;
        }
        false
    })));
    let check = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    let path = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    for _ in 0..2 {
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(1), w.finish_check(&check))
                .await
                .unwrap(),
            Err(Error::Unknown)
        );
        assert!(w.pending_check().is_some());
    }
    roots.revoke();
    assert_eq!(roots.retry_cleanup(), Err(Error::Busy));
    drop(w);
    let (e, mut roots) = roots.try_release().err().unwrap();
    assert_eq!(e, Error::Unknown);
    let mut calls = 1;
    while let Ok(next) = rx.recv_timeout(Duration::from_secs(4)) {
        assert_eq!(next, path);
        calls += 1;
        assert!(calls < 30);
    }
    assert_eq!(fs::read_to_string(path.join("data")).unwrap(), "ordinary");
    assert_eq!(roots.retry_cleanup(), Ok(()));
    assert!(!path.exists());
    assert_eq!(roots.retry_cleanup(), Ok(()));
    assert_eq!(roots.try_release().err().unwrap().0, Error::Unknown);
}

#[test]
fn d4_alias_ancestor_must_reject_both_directions() {
    let (d, _r, _w) = resources();
    let p = d.path();
    fs::create_dir_all(p.join("project/sub/state")).unwrap();
    let project = Pinned::project(&p.join("project")).unwrap();
    let nested = Pinned::project(&p.join("project/sub/state")).unwrap();
    // Simulate spellings resolved to these concrete objects on a folding mount.
    assert_eq!(
        project.separate(&p.join("PROJECT/sub/state"), &nested.fd),
        Err(Error::Denied)
    );
    assert_eq!(
        nested.separate(&p.join("PROJECT"), &project.fd),
        Err(Error::Denied)
    );
}

#[tokio::test]
async fn d4_revoke_after_pin_makes_zero_copies() {
    let (_d, r, mut w) = resources();
    let stop = r.clone();
    let (tx, rx) = mpsc::channel();
    trials::install(Some(Box::new(move |event| {
        match event {
            Event::BeforeCopy => stop.revoke(),
            Event::Remove(path) => tx.send(path.join("data").exists()).unwrap(),
            Event::Executing(..) => panic!("unexpected execution"),
            _ => {}
        }
        false
    })));
    let h = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    let status = w.finish_check(&h).await;
    assert!(
        !rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        "copy made after revocation"
    );
    assert!(matches!(status, Err(Error::Cancelled | Error::Conflict)));
    drop(w);
    expect_worker_release(r);
}

#[tokio::test]
async fn d4_pin_and_empty_removal_failure_never_release() {
    let (_d, r, mut w) = resources();
    let (tx, rx) = mpsc::channel();
    trials::install(Some(Box::new(move |event| match event {
        Event::FailPin(path) => {
            tx.send(path).unwrap();
            true
        }
        Event::Remove(_) => true,
        Event::BeforeCopy | Event::Executing(..) => panic!("copy or spawn before pin"),
        _ => false,
    })));
    let h = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    let status = w.finish_check(&h).await;
    drop(w);
    let path = rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(fs::read_dir(&path).unwrap().count(), 0);
    fs::remove_dir(&path).unwrap(); // fixture owner, never registration by string
    assert_eq!(status, Err(Error::Unknown));
    assert!(matches!(r.try_release(), Err((Error::Unknown, _))));
}

#[tokio::test]
async fn d4_pin_error_with_proven_empty_removal_is_io() {
    let (_d, r, mut w) = resources();
    let (tx, rx) = mpsc::channel();
    trials::install(Some(Box::new(move |event| match event {
        Event::FailPin(path) => {
            tx.send(path).unwrap();
            true
        }
        Event::BeforeCopy | Event::Executing(..) => panic!("copy or spawn before pin"),
        _ => false,
    })));
    let h = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    assert_eq!(w.finish_check(&h).await, Err(Error::Io));
    assert!(!rx.recv_timeout(Duration::from_secs(3)).unwrap().exists());
    drop(w);
    assert!(r.try_release().is_ok());
}

#[test]
fn d4_ancestor_before_mkdir_is_compared_by_object() {
    let (d, r, _w) = resources();
    let p = d.path();
    fs::create_dir(p.join("project/nested")).unwrap();
    let actual = directory(&p.join("project/nested")).unwrap();
    let missing = p.join("PROJECT/nested/new");
    assert_eq!(r.0.project.outside(&missing, &actual), Err(Error::Denied));
    assert!(!p.join("project/nested/new").exists());
    assert_eq!(
        r.0.project.outside(
            &p.join("system/new"),
            &directory(Path::new("/usr")).unwrap()
        ),
        Err(Error::Denied)
    );
    assert_eq!(bounded(Path::new(&"a".repeat(4096))), Err(Error::Limit));
}

#[test]
fn d4_poisoned_admission_cannot_report_release() {
    let (_d, r, w) = resources();
    drop(w);
    let other = r.clone();
    let fault = std::thread::spawn(move || other.admit::<()>(None, || panic!("simulated abort")));
    assert!(fault.join().is_err());
    assert!(r.verify().is_err());
    assert!(matches!(r.try_release(), Err((Error::Unknown, _))));
}

#[test]
fn d4_chinese_text_is_not_a_control_character() {
    assert_eq!(visible("价格"), "价格");
    assert_ne!(visible("\u{202e}"), "\u{202e}");
}

fn fail_second_open(path: &Path) {
    let project = path.to_owned();
    let mut opens = 0;
    trials::on_reopen(Some(Box::new(move |p| {
        if p == project {
            opens += 1;
            return opens == 2;
        }
        false
    })));
}

#[test]
fn transient_root_fault_in_a_file_read_revokes_siblings() {
    let (_dir, roots, workspace) = resources();
    let lease = roots.state_dir().unwrap();
    fail_second_open(roots.project_path().unwrap());
    assert_eq!(workspace.read("data"), Err(Error::Io));
    trials::on_reopen(None);
    assert_eq!(roots.verify(), Err(Error::Conflict));
    assert!(matches!(lease.metadata(), Err(Error::Conflict)));
}

#[test]
fn transient_root_fault_in_discovery_revokes_workspace() {
    let (_dir, roots, workspace) = resources();
    fail_second_open(roots.project_path().unwrap());
    assert!(matches!(roots.discovery(".", &["rs"]), Err(Error::Io)));
    trials::on_reopen(None);
    assert_eq!(workspace.read("data"), Err(Error::Conflict));
}

#[derive(Clone, Copy, Debug)]
enum EntryPoint {
    Workspace,
    Discovery,
    Read,
    Git,
    Create,
}

impl EntryPoint {
    fn reject(self, r: &WorkspaceRoots, w: &Workspace, path: &Path, expected: Error) {
        let cancel = Cancellation::new();
        match self {
            Self::Workspace => {
                let grants = vec![Grant {
                    path: "data".into(),
                    writable: false,
                }];
                let command = Command {
                    argv: vec!["/usr/bin/true".into()],
                    timeout: Duration::from_secs(1),
                };
                assert_eq!(r.workspace(grants, command).err(), Some(expected));
            }
            Self::Discovery => assert_eq!(r.discovery(".", &["rs"]).err(), Some(expected)),
            Self::Read => assert_eq!(w.read("data"), Err(expected)),
            Self::Git => assert_eq!(
                git::GitSnapshot::capture(path, w, &cancel).err(),
                Some(git::InspectError::Workspace(expected))
            ),
            Self::Create => assert_eq!(
                create::Target::open(path, w, "new", &cancel).err(),
                Some(create::Error::Workspace(expected))
            ),
        }
    }
}

#[test]
fn root_failure_fences_every_consumer_until_rebound() {
    use EntryPoint::*;
    for operation in [Workspace, Discovery, Read, Git, Create] {
        for replacement in [false, true] {
            let (dir, roots, workspace) = resources();
            let path = roots.project_path().unwrap().to_owned();
            let before = dir.path().join("prior");
            let lease = roots.state_dir().unwrap();
            if replacement {
                fs::rename(&path, &before).unwrap();
                fs::create_dir(&path).unwrap();
                fs::write(path.join("data"), "other").unwrap();
                operation.reject(&roots, &workspace, &path, Error::Conflict);
                fs::remove_file(path.join("data")).unwrap();
                fs::remove_dir(&path).unwrap();
                fs::rename(&before, &path).unwrap();
            } else {
                trials::on_reopen(Some(Box::new(|_| true)));
                operation.reject(&roots, &workspace, &path, Error::Io);
                trials::on_reopen(None);
            }
            assert!(!path.join("new").exists());
            assert_eq!(fs::read_to_string(path.join("data")).unwrap(), "ordinary");
            assert_eq!(lease.metadata().err(), Some(Error::Conflict));
            assert_eq!(workspace.read("data"), Err(Error::Conflict));
            drop((lease, workspace));
            assert!(roots.try_release().is_ok());
            let fresh = WorkspaceRoots::open(&path, dir.path().join("private"), &[]).unwrap();
            assert!(fresh.try_release().is_ok());
        }
    }
}

#[path = "stat_tests.rs"]
mod stat_tests;
