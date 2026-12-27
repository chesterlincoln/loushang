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

mod bound {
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
}

#[tokio::test]
async fn missing_program_is_not_a_failed_test() {
    let receipt = report(&["/usr/bin/ls-review-absent-command"]).await;
    assert_eq!(
        receipt.program(),
        Program::Rejected(LaunchFailure::NotFound)
    );
    assert_eq!(
        receipt.outcome(),
        CheckOutcome::LaunchFailed(LaunchFailure::NotFound)
    );
}

#[tokio::test]
async fn forged_status_text_never_replaces_the_kernel_outcome() {
    let script = "printf 'verification-ready' >&2; printf 'Passed'; exit 1";
    let r = report(&["/usr/bin/sh", "-c", script]).await;
    assert_eq!(r.outcome(), CheckOutcome::Exited(1));
    assert_eq!(r.stdout(), ("Passed", false));
    assert_eq!(r.stderr(), ("verification-ready", false));
    let debug = format!("{r:?}");
    assert!(
        !debug.contains("verification-ready")
            && !debug.contains("Passed")
            && !debug.contains("/usr/bin")
    );
}

#[tokio::test]
async fn real_timeout_records_actual_termination() {
    let (_root, mut w, _) = workspace(&["/usr/bin/sleep", "6"]);
    let plan = w.plan(Operation::Check).unwrap();
    let check = w.start_check(plan, &Cancellation::new()).unwrap();
    let r = w.finish_check_receipt(&check).await.unwrap();
    assert_eq!(r.outcome(), CheckOutcome::Timeout);
    assert_eq!(r.stop_reason(), Some(CheckStop::Timeout));
    assert!(matches!(
        r.program(),
        Program::Started(Some(Termination::Signal(15 | 9)))
    ));
    assert_eq!(r.cleanup(), Cleanup::OnTime);
}

#[tokio::test]
async fn truncation_and_drain_are_independent_for_real_output() {
    let r = report(&[
        "/usr/bin/python3",
        "-I",
        "-B",
        "-c",
        "import os; os.write(1,b'A'*70000); os.write(2,b'B'*65536)",
    ])
    .await;
    assert_eq!(r.outcome(), CheckOutcome::Exited(0));
    assert_eq!(r.stdout(), ("A".repeat(65536).as_str(), true));
    assert_eq!(r.stderr(), ("B".repeat(65536).as_str(), false));
    assert!(r.stdout_drained() && r.stderr_drained());
}

fn start(w: &mut Workspace) -> Check {
    w.start_check(w.plan(Operation::Check).unwrap(), &Cancellation::new())
        .unwrap()
}

// Observe only this test executable's own check, and only as a barrier
// before cancellation. The receipt remains the source of launch evidence.
const WAIT_SCRIPT: &str =
    r#"read -r task < task || :; if [ "$task" != complete ]; then exec /usr/bin/sleep 8; fi"#;

fn children(task: &std::path::Path) -> Vec<std::path::PathBuf> {
    fs::read_to_string(task.join("children"))
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|pid| pid.parse::<u32>().ok())
        .map(|pid| format!("/proc/{pid}/task/{pid}").into())
        .collect()
}

fn waiting_for_stop() -> bool {
    fs::read_dir("/proc/self/task")
        .unwrap()
        .flatten()
        .flat_map(|task| children(&task.path()))
        .filter(|launcher| {
            fs::read(launcher.join("cmdline")).is_ok_and(|args| {
                args.split(|b| *b == 0)
                    .any(|arg| arg == WAIT_SCRIPT.as_bytes())
            })
        })
        .flat_map(|launcher| children(&launcher))
        .flat_map(|init| children(&init))
        .any(|task| {
            fs::read(task.join("cmdline")).is_ok_and(|args| args == b"/usr/bin/sleep\x008\x00")
        })
}

#[tokio::test]
async fn only_original_slot_can_be_collected_once() {
    let (root, mut w, _) = workspace(&["/usr/bin/sh", "-c", WAIT_SCRIPT]);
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
    tokio::time::timeout(Duration::from_secs(2), async {
        while !waiting_for_stop() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the synthetic sleeper never became observable");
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
async fn legacy_claim_excludes_detailed_claim() {
    let (_root, mut w, _) = workspace(&["/usr/bin/true"]);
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
