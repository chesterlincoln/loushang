use super::*;

#[test]
fn terminal_before_stop_before_timeout() {
    assert!(matches!(
        first(Some(Decision::Program), true, true, true),
        Some(Decision::Program)
    ));
    assert!(matches!(
        first(Some(Decision::Setup(Setup::Isolation)), true, true, true),
        Some(Decision::Setup(Setup::Isolation))
    ));
    assert!(matches!(
        first(None, true, true, true),
        Some(Decision::Stopped(CheckStop::Cancelled))
    ));
    assert!(matches!(
        first(None, false, true, true),
        Some(Decision::Stopped(CheckStop::Timeout))
    ));
    assert!(matches!(
        first(None, false, false, true),
        Some(Decision::Supervision)
    ));
}

#[test]
fn even_an_open_output_after_exit_must_settle_as_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let cmd = Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: Duration::from_secs(3),
    };
    let mut child = launcher(&cmd, dir.path()).spawn().unwrap();
    let err = Output::new(child.stderr.take());
    // Replace the empty stdout of true with an independently held pipe.
    let (stream, _writer) = std::os::unix::net::UnixStream::pair().unwrap();
    let out = Output::new(Some(stream));
    let debt = Cancellation::new();
    let started = Instant::now();
    let result = drive(
        child,
        started + cmd.timeout,
        &Cancellation::new(),
        &mut Cleanup::new(&debt),
        out,
        err,
    );
    assert!(!result.unwrap().stdout_drained);
    assert!(debt.is_cancelled());
    assert!((SETTLE..cmd.timeout + SETTLE).contains(&started.elapsed()));
}

struct Broken<R>(R);
impl<R: AsFd> AsFd for Broken<R> {
    fn as_fd(&self) -> std::os::fd::BorrowedFd<'_> {
        self.0.as_fd()
    }
}
impl<R: Read> Read for Broken<R> {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        // Fail exactly when data is actually available.
        match self.0.read(&mut [0])? {
            0 => Ok(0),
            _ => Err(std::io::Error::other("read fault")),
        }
    }
}
#[test]
fn setup_failure_is_distinct_from_broken_ready_or_output_reads() {
    let dir = tempfile::tempdir().unwrap();
    let cmd = Command {
        argv: vec!["/usr/bin/echo".into(), "ok".into()],
        timeout: Duration::from_secs(3),
    };
    let cancel = Cancellation::new();
    let debt = Cancellation::new();
    let until = || Instant::now() + cmd.timeout;
    let child = launcher(&cmd, &dir.path().join("absent")).spawn().unwrap();
    assert!(matches!(
        supervise(child, until(), &cancel, &mut Cleanup::new(&debt),),
        Some(Observation {
            decision: Decision::Setup(Setup::Isolation),
            ..
        })
    ));
    let mut child = launcher(&cmd, dir.path()).spawn().unwrap();
    let out = Output::new(child.stdout.take());
    let err = Output::new(child.stderr.take().map(Broken));
    assert!(matches!(
        drive(child, until(), &cancel, &mut Cleanup::new(&debt), out, err),
        Some(Observation {
            stderr_drained: false,
            ..
        })
    ));
    let mut child = launcher(&cmd, dir.path()).spawn().unwrap();
    let out = Output::new(child.stdout.take().map(Broken));
    let err = Output::new(child.stderr.take());
    assert!(matches!(
        drive(child, until(), &cancel, &mut Cleanup::new(&debt), out, err),
        Some(Observation {
            stdout_drained: false,
            ..
        })
    ));
    assert!(!debt.is_cancelled());
}

#[test]
fn direct_scripts_use_the_kernel_interpreter_and_never_shell_fallback() {
    // Only this private test can select a synthetic executable from /work.
    // The public workspace continues to restrict commands to trusted /usr/bin.
    for (body, mode, expected) in [
        (
            "#!/usr/bin/sh\nexit 127\n",
            0o500,
            Program::Started(Some(Termination::Exit(127))),
        ),
        (
            "#!/usr/bin/sh\nexit 0\n",
            0o400,
            Program::Rejected(LaunchFailure::PermissionDenied),
        ),
        (
            "#!/usr/bin/ls-host-no-interpreter\nexit 0\n",
            0o500,
            Program::Rejected(LaunchFailure::NotFound),
        ),
        (
            "echo fallback-would-run\n",
            0o500,
            Program::Rejected(LaunchFailure::InvalidFormat),
        ),
    ] {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("direct");
        fs::write(&file, body).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(mode)).unwrap();
        let command = Command {
            argv: vec!["/work/direct".into()],
            timeout: Duration::from_secs(3),
        };
        let child = launcher(&command, root.path()).spawn().unwrap();
        let debt = Cancellation::new();
        let mut cleanup = Cleanup::new(&debt);
        let observation = supervise(
            child,
            Instant::now() + command.timeout,
            &Cancellation::new(),
            &mut cleanup,
        )
        .unwrap();
        assert_eq!(observation.program, expected);
        assert!(!observation.fault);
        assert!(observation.stdout.0.is_empty());
        assert_eq!(cleanup.seal(), crate::hosting::Cleanup::OnTime);
    }
}

fn initial_failure(subscribe: bool, broken: bool) -> Observation {
    use std::os::unix::net::UnixStream;
    fn diagnostic(data: &[u8]) -> UnixStream {
        let (rx, mut tx) = UnixStream::pair().unwrap();
        tx.write_all(data).unwrap();
        rx
    }
    let root = tempfile::tempdir().unwrap();
    let cmd = Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: Duration::from_secs(3),
    };
    let child = launcher(&cmd, root.path()).spawn().unwrap();
    trials::install(Some(Box::new(move |event| {
        matches!(
            (subscribe, event),
            (true, trials::Event::Subscribe) | (false, trials::Event::FirstHandle)
        )
    })));
    let out = Output::new(Some(diagnostic(b"starting")));
    let err = diagnostic(b"setup");
    let debt = Cancellation::new();
    let mut cleanup = Cleanup::new(&debt);
    let until = Instant::now() + cmd.timeout;
    let cancel = Cancellation::new();
    let observation = if broken {
        drive(
            child,
            until,
            &cancel,
            &mut cleanup,
            out,
            Output::new(Some(Broken(err))),
        )
    } else {
        drive(
            child,
            until,
            &cancel,
            &mut cleanup,
            out,
            Output::new(Some(err)),
        )
    }
    .unwrap();
    trials::install(None);
    assert_eq!(cleanup.seal(), crate::hosting::Cleanup::OnTime);
    assert!(matches!(
        observation.decision,
        Decision::Setup(Setup::Isolation)
    ));
    assert_eq!(observation.program, Program::NotAttempted);
    observation
}

#[test]
fn initial_refusal_preserves_diagnostics_and_checks_eof() {
    for subscribe in [false, true] {
        let o = initial_failure(subscribe, false);
        assert_eq!(o.stdout.0, "starting");
        assert_eq!(o.stderr.0, "setup");
        assert!(o.stdout_drained && o.stderr_drained && !o.fault);
    }
}

#[test]
fn initial_refusal_cannot_claim_drain_after_read_failure() {
    for subscribe in [false, true] {
        let o = initial_failure(subscribe, true);
        assert!(!o.stderr_drained);
        assert!(o.stdout_drained && o.fault);
    }
}
