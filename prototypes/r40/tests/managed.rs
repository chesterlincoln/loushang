use loushang::hosting::*;
use std::{fs, time::Duration};

fn binding() -> (tempfile::TempDir, WorkspaceRoots) {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("task"), "A").unwrap();
    let roots = WorkspaceRoots::initialize(project, dir.path().join("state"), &[]).unwrap();
    (dir, roots)
}

fn grants() -> Vec<Grant> {
    vec![Grant {
        path: "task".into(),
        writable: false,
    }]
}

fn open(roots: &WorkspaceRoots, case: &str) -> Workspace {
    roots
        .workspace(
            grants(),
            Command {
                argv: vec![format!("/usr/bin/{case}")],
                timeout: Duration::from_secs(3),
            },
        )
        .unwrap()
}

fn start(w: &mut Workspace) -> Check {
    let plan = w.plan(Operation::Check).unwrap();
    w.start_check(plan, &Cancellation::new()).unwrap()
}

fn failed(roots: WorkspaceRoots, expected: Error) -> WorkspaceRoots {
    let (reason, owner) = roots.try_release().expect_err("missing owner");
    assert_eq!(reason, expected);
    owner
}

#[tokio::test]
async fn no_command_or_wrong_owner_cannot_accept_or_collect() {
    let (dir, roots) = binding();
    let mut a = open(&roots, "true");
    let mut b = open(&roots, "false");
    for mut files in [
        roots.workspace_files(grants()).unwrap(),
        Workspace::open_files(dir.path().join("project"), grants()).unwrap(),
    ] {
        assert!(!files.can_check());
        assert!(matches!(files.plan(Operation::Check), Err(Error::Denied)));
        let plan = || a.plan(Operation::Check).unwrap();
        assert!(matches!(
            files.start_check(plan(), &Cancellation::new()),
            Err(Error::Denied)
        ));
        assert_eq!(
            files.execute(plan(), &Cancellation::new()).await,
            Err(Error::Denied)
        );
        assert!(files.pending_check().is_none());
    }
    assert!(matches!(
        b.start_check(a.plan(Operation::Check).unwrap(), &Cancellation::new()),
        Err(Error::Conflict)
    ));
    let ca = start(&mut a);
    let cb = start(&mut b);
    assert!(matches!(
        a.finish_check_receipt(&cb).await,
        Err(Error::Conflict)
    ));
    assert_eq!(b.finish_check(&ca).await, Err(Error::Conflict));
    assert_eq!(
        a.finish_check_receipt(&ca).await.unwrap().outcome(),
        CheckOutcome::Exited(0)
    );
    assert!(matches!(
        b.finish_check(&cb).await,
        Ok(Effect::Checked {
            status: Status::Failed,
            ..
        })
    ));
    drop((a, b));
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn permission_is_checked_before_admission_and_again_at_release() {
    let (_dir, roots) = binding();
    let mut w = open(&roots, "true");
    let plan = w.plan(Operation::Check).unwrap();
    roots.revoke();
    assert!(matches!(
        w.start_check(plan, &Cancellation::new()),
        Err(Error::Conflict)
    ));
    assert!(w.pending_check().is_none());
    drop(w);
    assert!(roots.try_release().is_ok());

    for (case, reason, outcome) in [
        ("gate-revoke", CheckStop::Cancelled, CheckOutcome::Cancelled),
        ("gate-cancel", CheckStop::Cancelled, CheckOutcome::Cancelled),
        ("gate-expire", CheckStop::Timeout, CheckOutcome::Timeout),
    ] {
        let (_dir, roots) = binding();
        let mut w = open(&roots, case);
        let c = start(&mut w);
        let r = w.finish_check_receipt(&c).await.unwrap();
        assert_eq!(r.program(), Program::NotAttempted);
        assert_eq!(r.stop_reason(), Some(reason));
        assert_eq!(r.outcome(), outcome);
        assert_eq!(roots.verify().is_ok(), case == "gate-cancel");
        drop(w);
        if case == "gate-expire" {
            failed(roots, Error::Unknown);
        } else {
            assert!(roots.try_release().is_ok());
        }
    }
}

#[tokio::test]
async fn revoke_stops_in_flight_and_allows_collection_before_release() {
    let (_dir, roots) = binding();
    let mut w = open(&roots, "fixture-wait");
    let check = start(&mut w);
    let roots = failed(roots, Error::Busy);
    let receipt = w.finish_check_receipt(&check).await.unwrap();
    assert_eq!(receipt.outcome(), CheckOutcome::Cancelled);
    assert_eq!(receipt.cleanup(), Cleanup::OnTime);
    assert_eq!(w.finish_check(&check).await, Err(Error::Conflict));
    drop(w);
    assert!(roots.try_release().is_ok());
}

#[tokio::test]
async fn uncertainty_fences_other_work_even_without_a_reader() {
    for case in [
        "d3-fault-then-zero",
        "fixture-ready-one",
        "fixture-owner-lost",
    ] {
        let (_dir, roots) = binding();
        let mut w = open(&roots, case);
        let mut other = open(&roots, "true");
        let plan = other.plan(Operation::Check).unwrap();
        let c = start(&mut w);
        tokio::time::timeout(Duration::from_secs(2), async {
            while roots.verify().is_ok() {
                tokio::time::sleep(Duration::from_millis(2)).await;
            }
        })
        .await
        .unwrap();
        assert!(matches!(
            other.start_check(plan, &Cancellation::new()),
            Err(Error::Conflict)
        ));
        let roots = failed(roots, Error::Unknown);
        if case == "fixture-owner-lost" {
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
            assert!(w.pending_check().is_some());
        } else {
            assert_eq!(
                w.finish_check_receipt(&c).await.unwrap().outcome(),
                CheckOutcome::Unknown
            );
            assert!(w.pending_check().is_none());
        }
        drop((w, other));
        failed(roots, Error::Unknown);
    }
    let (_dir, roots) = binding();
    let mut w = open(&roots, "true");
    let _c = start(&mut w);
    drop(w);
    failed(roots, Error::Unknown);
}

#[tokio::test]
async fn late_cleanup_cannot_restore_the_binding_or_promote_an_exit() {
    let (_dir, roots) = binding();
    let mut w = open(&roots, "fixture-late");
    let c = start(&mut w);
    let r = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match w.finish_check_receipt(&c).await {
                Err(Error::Unknown) if w.pending_check().is_some() => {
                    tokio::time::sleep(Duration::from_millis(5)).await
                }
                result => break result.unwrap(),
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(r.cleanup(), Cleanup::Late);
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
    drop(w);
    failed(roots, Error::Unknown);
}

#[tokio::test]
async fn only_the_original_binding_can_retry_a_transferred_copy() {
    for case in ["defer-pinned", "defer-unpinned"] {
        let (_dir, mut roots) = binding();
        assert_eq!(roots.retry_cleanup(), Err(Error::Denied));
        let mut w = open(&roots, case);
        let c = start(&mut w);
        assert!(matches!(
            w.finish_check_receipt(&c).await,
            Err(Error::Unknown)
        ));
        assert!(w.pending_check().is_none());
        assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
        let mut roots = failed(roots, Error::Unknown);
        assert_eq!(roots.retry_cleanup(), Err(Error::Busy));
        drop(w);
        assert_eq!(roots.retry_cleanup(), Err(Error::Unknown));
        let expected = if case == "defer-pinned" {
            Ok(())
        } else {
            Err(Error::Unknown)
        };
        assert_eq!(roots.retry_cleanup(), expected);
        failed(roots, Error::Unknown);
    }
}

#[tokio::test]
async fn same_binding_and_identical_commands_cannot_exchange_plans() {
    let (_dir, roots) = binding();
    let mut a = open(&roots, "true");
    let mut b = open(&roots, "true");
    let pa = a.plan(Operation::Check).unwrap();
    let pb = b.plan(Operation::Check).unwrap();
    assert_eq!(a.identity(), b.identity());
    assert_eq!(pa.fingerprint(), pb.fingerprint());
    assert_eq!(pa.preview(), pb.preview());
    assert!(matches!(
        a.start_check(pb, &Cancellation::new()),
        Err(Error::Conflict)
    ));
    assert_eq!(
        b.execute(pa, &Cancellation::new()).await,
        Err(Error::Conflict)
    );
    assert!(a.pending_check().is_none() && b.pending_check().is_none());
    drop((a, b));
    assert!(roots.try_release().is_ok());
}

async fn check_gate_fault(case: &str, expected: Option<CheckStop>) {
    // Each reader consumes a separate, independently admitted attempt.
    for detailed in [true, false] {
        let (_dir, roots) = binding();
        let mut w = open(&roots, case);
        let c = start(&mut w);
        if detailed {
            let r = w.finish_check_receipt(&c).await.unwrap();
            assert_eq!(r.program(), Program::NotAttempted, "{case}");
            assert_eq!(r.stop_reason(), expected, "{case}");
            assert_eq!(r.outcome(), CheckOutcome::Unknown, "{case}");
            assert_eq!(r.cleanup(), Cleanup::OnTime);
            assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
        } else {
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
            assert!(matches!(
                w.finish_check_receipt(&c).await,
                Err(Error::Conflict)
            ));
        }
        assert!(w.pending_check().is_none());
        assert_eq!(roots.verify(), Err(Error::Conflict));
        drop(w);
        failed(roots, Error::Unknown);
    }
}

#[tokio::test]
async fn gate_fault_alone_or_before_cancellation_does_not_invent_a_stop() {
    check_gate_fault("gate-fault", None).await;
    check_gate_fault("gate-fault-then-cancel", None).await;
}

#[tokio::test]
async fn gate_fault_keeps_simultaneous_cancel_even_at_expiry() {
    check_gate_fault("gate-fault-cancel", Some(CheckStop::Cancelled)).await;
    check_gate_fault("gate-fault-both", Some(CheckStop::Cancelled)).await;
}

#[tokio::test]
async fn gate_fault_keeps_simultaneous_expiry_without_cancel() {
    check_gate_fault("gate-fault-expire", Some(CheckStop::Timeout)).await;
}

#[tokio::test]
async fn legacy_unknown_and_detailed_signal_fence_the_same_way() {
    for detailed in [true, false] {
        let (_dir, roots) = binding();
        let mut w = roots
            .workspace(
                grants(),
                Command {
                    argv: ["/usr/bin/sh", "-c", "kill -TERM $$"]
                        .map(String::from)
                        .into(),
                    timeout: Duration::from_secs(3),
                },
            )
            .unwrap();
        let c = start(&mut w);
        if detailed {
            assert_eq!(
                w.finish_check_receipt(&c).await.unwrap().outcome(),
                CheckOutcome::Signalled(15)
            );
        } else {
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
        }
        assert!(w.pending_check().is_none());
        drop(w);
        failed(roots, Error::Unknown);
    }
}
