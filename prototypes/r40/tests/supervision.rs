use loushang::hosting::*;
use std::{fs, time::Duration};

fn begin(case: &str) -> (tempfile::TempDir, Workspace, Check) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("task"), "A").unwrap();
    let cmd = Command {
        argv: vec![format!("/usr/bin/d3-{case}")],
        timeout: Duration::from_secs(3),
    };
    let mut w = Workspace::open(
        dir.path(),
        vec![Grant {
            path: "task".into(),
            writable: false,
        }],
        cmd,
    )
    .unwrap();
    let c = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    (dir, w, c)
}

async fn settled(case: &str) -> CheckReceipt {
    let (_dir, mut w, c) = begin(case);
    let r = w.finish_check_receipt(&c).await.unwrap();
    assert!(w.pending_check().is_none());
    assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
    assert_eq!(r.cleanup(), Cleanup::OnTime);
    r
}

async fn original(case: &str) -> Result<Effect, Error> {
    let (_dir, mut w, c) = begin(case);
    let outcome = w.finish_check(&c).await;
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Conflict)
    ));
    outcome
}

#[tokio::test]
async fn setup_is_terminal_but_readiness_is_not() {
    for failure in ["reaped", "eof", "mismatch", "attach-failed"] {
        for stop in ["cancel", "expire", "both"] {
            let case = format!("{failure}.{stop}");
            let r = settled(&case).await;
            assert_eq!(r.program(), Program::NotAttempted);
            assert_eq!(r.stop_reason(), None);
            assert_eq!(r.outcome(), CheckOutcome::Unavailable(Setup::Isolation));
            assert_eq!(original(&case).await, Err(Error::Isolation));
        }
    }
    let r = settled("snapshot.both").await;
    assert_eq!(r.program(), Program::NotAttempted);
    assert_eq!(r.stop_reason(), None);
    assert_eq!(r.outcome(), CheckOutcome::Unavailable(Setup::Snapshot));
    assert_eq!(original("snapshot.both").await, Err(Error::Io));
    for (case, reason, outcome, legacy) in [
        (
            "ready.both",
            CheckStop::Cancelled,
            CheckOutcome::Cancelled,
            Error::Cancelled,
        ),
        (
            "ready.expire",
            CheckStop::Timeout,
            CheckOutcome::Timeout,
            Error::Unknown,
        ),
        (
            "cancel-before-eof",
            CheckStop::Cancelled,
            CheckOutcome::Cancelled,
            Error::Cancelled,
        ),
        (
            "timeout-before-setup",
            CheckStop::Timeout,
            CheckOutcome::Timeout,
            Error::Unknown,
        ),
    ] {
        let r = settled(case).await;
        assert_eq!(r.program(), Program::NotAttempted);
        assert_eq!(r.stop_reason(), Some(reason));
        assert_eq!(r.outcome(), outcome);
        assert_eq!(original(case).await, Err(legacy));
    }
}

#[tokio::test]
async fn supervision_failure_survives_a_clean_exit_and_recovery() {
    for (case, stop, code) in [
        ("fault-then-zero", None, 0),
        ("fault-then-one", None, 1),
        ("fault-after-eof", None, 0),
        ("zero-then-fault", None, 0),
        ("fault-before-cancel", None, 0),
        ("fault-at-cancel", Some(CheckStop::Cancelled), 0),
        ("timeout-before-fault", Some(CheckStop::Timeout), 0),
    ] {
        let r = settled(case).await;
        assert_eq!(r.program(), Program::Started(Some(Termination::Exit(code))));
        assert_eq!(r.stop_reason(), stop);
        assert_eq!(r.outcome(), CheckOutcome::Unknown);
        assert!(r.stdout_drained() && r.stderr_drained());
        assert_eq!(original(case).await, Err(Error::Unknown));
    }
    let r = settled("retry-interrupted").await;
    assert_eq!(r.outcome(), CheckOutcome::Exited(0));
}

#[tokio::test]
async fn possible_tree_or_missing_release_proof_never_issues_a_receipt() {
    for case in [
        "pin-lost",
        "cancel-on-setup",
        "expire-before-ready",
        "pipe-error",
        "init-live",
        "mount-held",
        "pipes-held",
        "copy-held",
        "launcher-live",
        "watcher-held",
    ] {
        let (_dir, mut w, c) = begin(case);
        assert!(
            matches!(w.finish_check_receipt(&c).await, Err(Error::Unknown)),
            "{case}"
        );
        assert!(w.pending_check().is_some());
        c.cancel();
        assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
        assert!(matches!(
            w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new()),
            Err(Error::Busy)
        ));
    }
}

#[tokio::test]
async fn reconciliation_can_only_release_the_same_slot() {
    for (case, stop) in [
        ("pin-late", None),
        ("timeout-late", Some(CheckStop::Timeout)),
    ] {
        let (_dir, mut w, c) = begin(case);
        assert!(matches!(
            w.finish_check_receipt(&c).await,
            Err(Error::Unknown)
        ));
        assert!(w.pending_check().is_some());
        // Explicitly authorized stop after debt. The fake uses it as a test barrier.
        c.cancel();
        let recovered = w.pending_check().unwrap();
        let r = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match w.finish_check_receipt(&recovered).await {
                    Err(Error::Unknown) if w.pending_check().is_some() => {
                        tokio::time::sleep(Duration::from_millis(5)).await
                    }
                    Ok(r) => return r,
                    other => panic!("unexpected {other:?}"),
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(r.stop_reason(), stop);
        assert_eq!(r.outcome(), CheckOutcome::Unknown);
        assert_eq!(r.cleanup(), Cleanup::Late);
        assert_eq!(r.program(), Program::NotAttempted);
        assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
    }
    let r = settled("no-birth").await;
    assert_eq!(r.outcome(), CheckOutcome::Unavailable(Setup::Isolation));
}
