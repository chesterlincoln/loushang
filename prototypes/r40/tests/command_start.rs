use loushang::hosting::*;
use std::{fs, time::Duration};

fn workspace(args: &[&str]) -> (tempfile::TempDir, Workspace, Command) {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("task"), "A").unwrap();
    let command = Command {
        argv: args.iter().copied().map(String::from).collect(),
        timeout: Duration::from_secs(3),
    };
    let w = Workspace::open(
        root.path(),
        vec![Grant {
            path: "task".into(),
            writable: false,
        }],
        command.clone(),
    )
    .unwrap();
    (root, w, command)
}

async fn report(args: &[&str]) -> CheckReceipt {
    let (root, mut w, command) = workspace(args);
    let p = w.plan(Operation::Check).unwrap();
    let expected = (p.version().to_owned(), p.fingerprint().to_owned());
    let c = w.start_check(p, &Cancellation::new()).unwrap();
    let r = w.finish_check_receipt(&c).await.unwrap();
    assert_eq!(r.command(), &command);
    assert_eq!(r.plan().version(), expected.0);
    assert_eq!(r.plan().fingerprint(), expected.1);
    assert_eq!(r.plan().operation(), &Operation::Check);
    assert_eq!(r.cleanup(), Cleanup::OnTime);
    assert!(w.pending_check().is_none());
    assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
    assert_eq!(fs::read(root.path().join("task")).unwrap(), b"A");
    r
}

#[tokio::test]
async fn only_proven_normal_exits_are_candidates() {
    for (args, code) in [
        (vec!["/usr/bin/true"], 0),
        (vec!["/usr/bin/false"], 1),
        (vec!["/usr/bin/sh", "-c", "exit 126"], 126),
        (vec!["/usr/bin/sh", "-c", "exit 127"], 127),
        (vec!["/usr/bin/sh", "-c", "exit 143"], 143),
    ] {
        let r = report(&args).await;
        assert_eq!(r.program(), Program::Started(Some(Termination::Exit(code))));
        assert_eq!(r.outcome(), CheckOutcome::Exited(code));
        assert_eq!(r.stop_reason(), None);
    }
    let r = report(&["/usr/bin/sh", "-c", "kill -TERM $$"]).await;
    assert_eq!(r.program(), Program::Started(Some(Termination::Signal(15))));
    assert_eq!(r.outcome(), CheckOutcome::Signalled(15));
}

#[tokio::test]
async fn missing_file_or_interpreter_is_not_a_failed_check() {
    for (path, reason) in [
        ("/usr/bin/ls-review-absent-command", LaunchFailure::NotFound),
        ("/usr/bin/fixture-no-x", LaunchFailure::PermissionDenied),
        ("/usr/bin/fixture-no-interpreter", LaunchFailure::NotFound),
        ("/usr/bin/fixture-format", LaunchFailure::InvalidFormat),
    ] {
        let r = report(&[path]).await;
        assert_eq!(r.program(), Program::Rejected(reason));
        assert_eq!(r.outcome(), CheckOutcome::LaunchFailed(reason));
    }
}

#[tokio::test]
async fn setup_and_shutdown_do_not_create_results() {
    for (path, stage) in [
        ("/usr/bin/fixture-mount", Setup::Isolation),
        ("/usr/bin/fixture-copy", Setup::Snapshot),
    ] {
        let r = report(&[path]).await;
        assert_eq!(r.program(), Program::NotAttempted);
        assert_eq!(r.outcome(), CheckOutcome::Unavailable(stage));
    }
    let r = report(&["/usr/bin/fixture-pre-cancel"]).await;
    assert_eq!(r.program(), Program::NotAttempted);
    assert_eq!(r.outcome(), CheckOutcome::Cancelled);
    let r = report(&["/usr/bin/fixture-pre-timeout"]).await;
    assert_eq!(r.program(), Program::NotAttempted);
    assert_eq!(r.outcome(), CheckOutcome::Timeout);
    let r = report(&["/usr/bin/fixture-timeout"]).await;
    assert_eq!(r.stop_reason(), Some(CheckStop::Timeout));
    assert_eq!(r.program(), Program::Started(Some(Termination::Exit(0))));
    assert_eq!(r.outcome(), CheckOutcome::Timeout);
}

#[tokio::test]
async fn no_output_or_wrapper_code_can_prove_exec() {
    for path in [
        "fixture-ready-zero",
        "fixture-ready-one",
        "fixture-ready-127",
    ] {
        let r = report(&[&format!("/usr/bin/{path}")]).await;
        assert_eq!(r.program(), Program::Unconfirmed);
        assert_eq!(r.outcome(), CheckOutcome::Unknown);
        assert_eq!(r.stderr(), ("verification-ready\n", false));
    }
    let r = report(&["/usr/bin/fixture-lost-exit"]).await;
    assert_eq!(r.program(), Program::Started(None));
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
    let r = report(&["/usr/bin/fixture-drain-error"]).await;
    assert_eq!(r.program(), Program::Started(Some(Termination::Exit(0))));
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
    let r = report(&["/usr/bin/fixture-output"]).await;
    assert_eq!(r.outcome(), CheckOutcome::Exited(1));
    assert_eq!(r.stdout(), ("x".repeat(65536).as_str(), true));
    assert_eq!(r.stderr(), ("verification-ready\n", false));
    assert!(!format!("{r:?}").contains("verification-ready"));
}

#[tokio::test]
async fn legacy_consumers_cannot_record_non_evidence() {
    for (args, expected) in [
        (vec!["/usr/bin/false"], Ok(Status::Failed)),
        (vec!["/usr/bin/true"], Ok(Status::Passed)),
        (vec!["/usr/bin/sh", "-c", "exit 127"], Ok(Status::Failed)),
        (
            vec!["/usr/bin/sh", "-c", "kill -TERM $$"],
            Err(Error::Unknown),
        ),
        (
            vec!["/usr/bin/ls-review-absent-command"],
            Err(Error::Isolation),
        ),
        (vec!["/usr/bin/fixture-mount"], Err(Error::Isolation)),
        (vec!["/usr/bin/fixture-copy"], Err(Error::Io)),
        (vec!["/usr/bin/fixture-pre-cancel"], Err(Error::Cancelled)),
        (vec!["/usr/bin/fixture-pre-timeout"], Err(Error::Unknown)),
        (vec!["/usr/bin/fixture-timeout"], Ok(Status::Timeout)),
        (vec!["/usr/bin/fixture-ready-zero"], Err(Error::Unknown)),
        (vec!["/usr/bin/fixture-ready-one"], Err(Error::Unknown)),
    ] {
        let (_root, mut w, _) = workspace(&args);
        let p = w.plan(Operation::Check).unwrap();
        let out = w.execute(p, &Cancellation::new()).await.map(|e| match e {
            Effect::Checked { status, .. } => status,
            Effect::Written { .. } => panic!("unexpected write"),
        });
        assert_eq!(out, expected, "{args:?}");
    }
}

fn start(w: &mut Workspace) -> Check {
    w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap()
}

#[tokio::test]
async fn only_original_slot_can_be_collected_once() {
    let (root, mut w, _) = workspace(&["/usr/bin/fixture-wait"]);
    let p = w.plan(Operation::Check).unwrap();
    fs::write(root.path().join("task"), "changed").unwrap();
    assert!(matches!(
        w.start_check(p, &Cancellation::new()),
        Err(Error::Conflict)
    ));
    let pre = Cancellation::new();
    pre.cancel();
    assert!(matches!(
        w.start_check(w.plan(Operation::Check).unwrap(), &pre),
        Err(Error::Cancelled)
    ));
    assert!(w.pending_check().is_none());
    let c = start(&mut w);
    {
        let mut waiting = std::pin::pin!(w.finish_check_receipt(&c));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(waiting.as_mut().poll(&mut cx).is_pending());
    }
    assert!(matches!(
        w.start_check(w.plan(Operation::Check).unwrap(), &pre),
        Err(Error::Busy)
    ));
    c.cancel();
    let recovered = w.pending_check().unwrap();
    let r = w.finish_check_receipt(&recovered).await.unwrap();
    assert_eq!(r.outcome(), CheckOutcome::Cancelled);
    assert_eq!(r.program(), Program::Started(Some(Termination::Signal(15))));
    fs::write(root.path().join("task"), "complete").unwrap();
    let next = start(&mut w);
    c.cancel();
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Conflict)
    ));
    assert_eq!(
        w.finish_check_receipt(&next).await.unwrap().outcome(),
        CheckOutcome::Exited(0)
    );
}

#[tokio::test]
async fn late_cleanup_never_upgrades_an_exit() {
    assert_eq!(late("/usr/bin/fixture-late").await.stop_reason(), None);
}

async fn late(path: &str) -> CheckReceipt {
    let (_root, mut w, _) = workspace(&[path]);
    let c = start(&mut w);
    let end = tokio::time::Instant::now() + Duration::from_secs(5);
    assert!(matches!(
        tokio::time::timeout_at(end, w.finish_check_receipt(&c))
            .await
            .unwrap(),
        Err(Error::Unknown)
    ));
    assert!(w.pending_check().is_some());
    assert!(matches!(
        w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new()),
        Err(Error::Busy)
    ));
    c.cancel(); // controlled late stop after the Fake already fixed the cause
    let c = w.pending_check().unwrap();
    loop {
        assert!(tokio::time::Instant::now() < end);
        match tokio::time::timeout_at(end, w.finish_check_receipt(&c))
            .await
            .unwrap()
        {
            Err(Error::Unknown) => {
                assert!(w.pending_check().is_some());
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            Ok(r) => {
                assert_eq!(r.cleanup(), Cleanup::Late);
                assert_eq!(r.program(), Program::Started(Some(Termination::Exit(0))));
                assert_eq!(r.outcome(), CheckOutcome::Unknown);
                assert!(w.pending_check().is_none());
                return r;
            }
            e => panic!("unexpected {e:?}"),
        }
    }
}

#[tokio::test]
async fn lost_owner_keeps_fence_across_both_endpoints() {
    let (_root, mut w, _) = workspace(&["/usr/bin/fixture-owner-lost"]);
    let c = start(&mut w);
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Unknown)
    ));
    assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
    assert!(w.pending_check().is_some());
    assert!(matches!(
        w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new()),
        Err(Error::Busy)
    ));
}

#[tokio::test]
async fn legacy_claim_excludes_detailed_claim() {
    let (_root, mut w, _) = workspace(&["/usr/bin/fixture-completed"]);
    let c = start(&mut w);
    assert!(matches!(
        w.finish_check(&c).await,
        Ok(Effect::Checked {
            status: Status::Passed,
            ..
        })
    ));
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Conflict)
    ));
}

#[tokio::test]
async fn late_cleanup_retains_first_stop_even_if_program_exits_zero() {
    let r = late("/usr/bin/fixture-late-cancel").await;
    assert_eq!(r.stop_reason(), Some(CheckStop::Cancelled));
}

async fn legacy(case: &str) -> Result<Status, Error> {
    let (_root, mut w, _) = workspace(&[&format!("/usr/bin/{case}")]);
    let c = start(&mut w);
    let out = w.finish_check(&c).await.map(|e| match e {
        Effect::Checked { status, .. } => status,
        Effect::Written { .. } => panic!("unexpected write"),
    });
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Conflict)
    ));
    out
}

#[tokio::test]
async fn observe_both_streams_independently_of_stop_and_truncation() {
    for (tag, reason) in [
        ("cancel", CheckStop::Cancelled),
        ("timeout", CheckStop::Timeout),
    ] {
        for stream in ["stdout", "stderr"] {
            let r = report(&[&format!("/usr/bin/fixture-{tag}-{stream}-error")]).await;
            assert_eq!(r.stop_reason(), Some(reason));
            assert_eq!(r.outcome(), CheckOutcome::Unknown);
            assert_eq!(r.stdout_drained(), stream != "stdout");
            assert_eq!(r.stderr_drained(), stream != "stderr");
            assert_eq!(r.stdout().1, stream == "stdout"); // error even after truncation
            assert!(!r.stderr().1);
        }
        let name = format!("fixture-{tag}-truncated");
        let r = report(&[&format!("/usr/bin/{name}")]).await;
        assert_eq!(r.program(), Program::Started(Some(Termination::Exit(0))));
        assert_eq!(r.stop_reason(), Some(reason));
        assert!(r.stdout_drained() && r.stderr_drained());
        assert_eq!(r.stdout(), ("x".repeat(65536).as_str(), true));
        let expected = if tag == "cancel" {
            (CheckOutcome::Cancelled, Status::Cancelled)
        } else {
            (CheckOutcome::Timeout, Status::Timeout)
        };
        assert_eq!(r.outcome(), expected.0);
        assert_eq!(legacy(&name).await, Ok(expected.1));
    }
}

#[tokio::test]
async fn first_registered_cause_survives_later_observations() {
    for (case, stop, outcome, old) in [
        (
            "fixture-exit-tie",
            None,
            CheckOutcome::Exited(0),
            Ok(Status::Passed),
        ),
        (
            "fixture-rejected-then-stop",
            None,
            CheckOutcome::LaunchFailed(LaunchFailure::PermissionDenied),
            Err(Error::Isolation),
        ),
        (
            "fixture-stop-tie",
            Some(CheckStop::Cancelled),
            CheckOutcome::Cancelled,
            Ok(Status::Cancelled),
        ),
        (
            "fixture-timeout-then-cancel",
            Some(CheckStop::Timeout),
            CheckOutcome::Timeout,
            Ok(Status::Timeout),
        ),
    ] {
        let r = report(&[&format!("/usr/bin/{case}")]).await;
        assert_eq!(r.stop_reason(), stop);
        assert_eq!(r.outcome(), outcome);
        assert_eq!(legacy(case).await, old);
    }
}

#[tokio::test]
async fn contradictory_observation_cannot_be_a_normal_exit() {
    let r = report(&["/usr/bin/fixture-contradiction"]).await;
    assert_eq!(r.program(), Program::NotAttempted);
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
    assert_eq!(legacy("fixture-contradiction").await, Err(Error::Unknown));
}

#[tokio::test]
async fn first_stop_never_masks_incomplete_launch_or_exit_evidence() {
    for (tag, reason) in [
        ("cancel", CheckStop::Cancelled),
        ("timeout", CheckStop::Timeout),
    ] {
        for (fault, program) in [
            ("unconfirmed", Program::Unconfirmed),
            ("exit-lost", Program::Started(None)),
        ] {
            let name = format!("fixture-{tag}-{fault}");
            let r = report(&[&format!("/usr/bin/{name}")]).await;
            assert_eq!(r.program(), program);
            assert_eq!(r.stop_reason(), Some(reason));
            assert_eq!(r.outcome(), CheckOutcome::Unknown);
            assert_eq!(legacy(&name).await, Err(Error::Unknown));
        }
    }
}
