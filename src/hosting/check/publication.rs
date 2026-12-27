use super::tests::binding;
use super::*;
use std::sync::mpsc;

fn managed(roots: &WorkspaceRoots) -> Workspace {
    managed_command(roots, "/usr/bin/true")
}
fn managed_command(roots: &WorkspaceRoots, path: &str) -> Workspace {
    std::fs::write(roots.project_path().unwrap().join("task"), "A").unwrap();
    roots
        .workspace(
            vec![Grant {
                path: "task".into(),
                writable: false,
            }],
            Command {
                argv: vec![path.into()],
                timeout: Duration::from_secs(3),
            },
        )
        .unwrap()
}

#[tokio::test]
async fn panic_before_publication_fences_binding_without_collection() {
    let (_d, roots) = binding();
    let mut w = managed(&roots);
    let mut sibling = managed(&roots);
    let prepared = sibling.plan(Operation::Check).unwrap();
    let (tx, rx) = mpsc::channel();
    trials::install(Some(Box::new(move |event| {
        if matches!(event, trials::Event::Publishing) {
            tx.send(()).unwrap();
            panic!("injected owner interruption")
        }
        false
    })));
    let c = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    rx.recv_timeout(Duration::from_secs(4)).unwrap();
    // Wait for the worker's sender to close without invoking either finish API.
    let end = std::time::Instant::now() + Duration::from_secs(1);
    while roots.verify().is_ok() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(roots.verify(), Err(Error::Conflict));
    assert!(matches!(
        sibling.start_check(prepared, &Cancellation::new()),
        Err(Error::Conflict)
    ));
    assert_eq!(
        roots.try_release().expect_err("lost owner").0,
        Error::Unknown
    );
    assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
    assert!(w.pending_check().is_some());
}

#[tokio::test]
async fn delayed_publication_cannot_upgrade_a_clean_exit() {
    let (_d, roots) = binding();
    let mut w = managed(&roots);
    trials::install(Some(Box::new(|event| {
        if matches!(event, trials::Event::Publishing) {
            std::thread::sleep(Duration::from_millis(2100));
        }
        false
    })));
    let c = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
    let end = std::time::Instant::now() + Duration::from_secs(2);
    while w.pending_check().is_some() {
        assert!(std::time::Instant::now() < end);
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
    }
    drop(w);
    assert_eq!(
        roots.try_release().expect_err("lost owner").0,
        Error::Unknown
    );
}

#[tokio::test]
async fn gate_failure_preserves_a_concurrent_stop_but_never_claims_launch() {
    for (stop, expire, expected) in [
        (true, false, Some(CheckStop::Cancelled)),
        (false, false, None),
        (false, true, Some(CheckStop::Timeout)),
        (true, true, Some(CheckStop::Cancelled)),
    ] {
        let (_d, roots) = binding();
        let mut w = managed(&roots);
        let cancel = Cancellation::new();
        let inner = cancel.clone();
        trials::install(Some(Box::new(move |event| {
            let trials::Event::FinalPermit(deadline) = event else {
                return false;
            };
            if expire {
                std::thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
            }
            if stop {
                inner.cancel();
            }
            true
        })));
        let c = w
            .start_check(w.plan(Operation::Check).unwrap(), &cancel)
            .unwrap();
        let receipt = w.finish_check_receipt(&c).await.unwrap();
        assert_eq!(receipt.program(), Program::NotAttempted);
        assert_eq!(receipt.stop_reason(), expected);
        assert_eq!(receipt.outcome(), CheckOutcome::Unknown);
        assert_eq!(receipt.cleanup(), Cleanup::OnTime);
        drop(w);
        assert_eq!(
            roots.try_release().expect_err("lost owner").0,
            Error::Unknown
        );
    }
}

#[tokio::test]
async fn loss_of_either_birth_preserves_the_slot_but_not_the_copy() {
    for index in [1, 2] {
        let (_d, roots) = binding();
        let mut w = managed(&roots);
        let (tx, rx) = mpsc::channel();
        trials::install(Some(Box::new(move |event| {
            match event {
                trials::Event::Birth(n) => return n == index,
                trials::Event::Remove(path) => tx.send(path).unwrap(),
                _ => (),
            }
            false
        })));
        let c = w
            .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
            .unwrap();
        assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
        let copy = rx.recv_timeout(Duration::from_secs(4)).unwrap();
        assert!(!copy.exists());
        assert!(w.pending_check().is_some());
        assert!(matches!(
            w.finish_check_receipt(&c).await,
            Err(Error::Unknown)
        ));
        assert_eq!(
            roots.try_release().expect_err("lost owner").0,
            Error::Unknown
        );
    }
}

#[tokio::test]
async fn delayed_publication_preserves_real_exit_without_making_it_eligible() {
    let (_d, roots) = binding();
    let mut w = managed(&roots);
    let (release, ready) = mpsc::channel();
    trials::install(Some(Box::new(move |event| {
        if matches!(event, trials::Event::Publishing) {
            ready.recv_timeout(Duration::from_secs(6)).unwrap();
        }
        false
    })));
    let c = w
        .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap();
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Unknown)
    ));
    assert!(w.pending_check().is_some());
    release.send(()).unwrap();
    let r = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            match w.finish_check_receipt(&c).await {
                Err(Error::Unknown) if w.pending_check().is_some() => {
                    tokio::time::sleep(Duration::from_millis(5)).await
                }
                value => break value.unwrap(),
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(r.program(), Program::Started(Some(Termination::Exit(0))));
    assert_eq!(r.cleanup(), Cleanup::Late);
    assert_eq!(r.outcome(), CheckOutcome::Unknown);
    assert_eq!(w.finish_check(&c).await, Err(Error::Conflict));
    drop(w);
    assert_eq!(
        roots.try_release().expect_err("lost owner").0,
        Error::Unknown
    );
}

#[tokio::test]
async fn contradictory_launcher_status_fences_both_consumers() {
    for detailed in [true, false] {
        let (_d, roots) = binding();
        let mut w = managed(&roots);
        trials::install(Some(Box::new(|event| {
            matches!(event, trials::Event::LauncherExit)
        })));
        let c = w
            .start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
            .unwrap();
        if detailed {
            let r = w.finish_check_receipt(&c).await.unwrap();
            assert_eq!(r.program(), Program::Started(Some(Termination::Exit(0))));
            assert_eq!(r.outcome(), CheckOutcome::Unknown);
            assert_eq!(r.cleanup(), Cleanup::OnTime);
        } else {
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
        }
        drop(w);
        assert_eq!(roots.try_release().unwrap_err().0, Error::Unknown);
    }
}

fn dispatch(w: &mut Workspace) -> Check {
    w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap()
}

#[tokio::test]
async fn observed_exec_survives_followup_setup_failure() {
    use trials::Event::*;
    for detailed in [true, false] {
        let (_d, roots) = binding();
        let mut w = managed(&roots);
        let (tx, rx) = mpsc::channel();
        trials::install(Some(Box::new(move |event| {
            match event {
                AfterExec => return true,
                Terminal(2, end) => tx.send(end).unwrap(),
                _ => (),
            }
            false
        })));
        let c = dispatch(&mut w);
        if detailed {
            let r = w.finish_check_receipt(&c).await.unwrap();
            let end = rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(matches!(end, Termination::Signal(_)));
            assert_eq!(r.program(), Program::Started(Some(end)));
            assert_eq!(r.outcome(), CheckOutcome::Unknown);
            assert_eq!(r.stop_reason(), None);
            assert_eq!(r.cleanup(), Cleanup::OnTime);
        } else {
            assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
        }
        assert!(w.pending_check().is_none());
        drop(w);
        assert_eq!(roots.try_release().unwrap_err().0, Error::Unknown);
    }
}

#[tokio::test]
async fn rejected_exec_cross_checks_launcher_without_losing_the_refusal() {
    use trials::Event::*;
    for forced in [None, Some(0), Some(1)] {
        for detailed in [true, false] {
            let (_d, roots) = binding();
            let mut w = managed_command(&roots, "/usr/bin/ls-review-absent-command");
            trials::install(Some(Box::new(move |event| {
                matches!(
                    (forced, event),
                    (Some(1), LauncherExit) | (Some(0), LauncherZero)
                )
            })));
            let c = dispatch(&mut w);
            if detailed {
                let r = w.finish_check_receipt(&c).await.unwrap();
                assert_eq!(r.program(), Program::Rejected(LaunchFailure::NotFound));
                let expected = if forced.is_some() {
                    CheckOutcome::Unknown
                } else {
                    CheckOutcome::LaunchFailed(LaunchFailure::NotFound)
                };
                assert_eq!(r.outcome(), expected);
                assert_eq!(r.cleanup(), Cleanup::OnTime);
                assert_eq!(r.stop_reason(), None);
            } else {
                let expected = if forced.is_some() {
                    Error::Unknown
                } else {
                    Error::Isolation
                };
                assert_eq!(w.finish_check(&c).await, Err(expected));
            }
            assert!(w.pending_check().is_none());
            drop(w);
            if forced.is_some() {
                assert_eq!(roots.try_release().unwrap_err().0, Error::Unknown);
            } else {
                assert!(roots.try_release().is_ok());
            }
        }
    }
}

#[tokio::test]
async fn initial_refusal_with_a_failed_observation_recovers_only_release() {
    use trials::Event::*;
    for subscribe in [true, false] {
        let (_d, roots) = binding();
        let mut w = managed(&roots);
        let (tx, rx) = mpsc::channel();
        let mut fault = true;
        trials::install(Some(Box::new(move |event| match event {
            Subscribe => subscribe,
            FirstHandle => !subscribe,
            WaitFault => std::mem::take(&mut fault),
            Remove(copy) => {
                tx.send(copy).unwrap();
                false
            }
            _ => false,
        })));
        let c = dispatch(&mut w);
        let r = w.finish_check_receipt(&c).await.unwrap();
        assert!(!rx.recv_timeout(Duration::from_secs(2)).unwrap().exists());
        assert_eq!(r.program(), Program::NotAttempted);
        assert_eq!(r.outcome(), CheckOutcome::Unknown);
        assert_eq!(r.stop_reason(), None);
        assert_eq!(r.cleanup(), Cleanup::OnTime);
        assert!(r.stdout_drained() && r.stderr_drained());
        assert!(w.pending_check().is_none());
        drop(w);
        assert_eq!(roots.try_release().unwrap_err().0, Error::Unknown);
    }
}

#[tokio::test]
async fn initial_refusal_without_launcher_wait_keeps_the_slot() {
    use trials::Event::*;
    let (_d, roots) = binding();
    let mut w = managed(&roots);
    trials::install(Some(Box::new(|event| {
        matches!(event, Subscribe | WaitLost)
    })));
    let c = dispatch(&mut w);
    assert!(matches!(
        w.finish_check_receipt(&c).await,
        Err(Error::Unknown)
    ));
    assert!(w.pending_check().is_some());
    assert_eq!(w.finish_check(&c).await, Err(Error::Unknown));
    assert!(w.pending_check().is_some());
    assert_eq!(roots.try_release().unwrap_err().0, Error::Unknown);
}
