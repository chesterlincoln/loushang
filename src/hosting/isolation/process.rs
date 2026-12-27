//! Linux bubblewrap with its default PID namespace reaper. The trusted shell
//! waits at the gate while both pidfds are pinned. Never signal a numeric PID.
use super::*;
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    process::{Pid, PidfdFlags, Signal, pidfd_open, pidfd_send_signal},
};
use std::{
    io::{Read, Write},
    os::fd::{AsFd, OwnedFd},
    os::unix::fs::MetadataExt,
    process::{Child, ExitStatus},
};

const READY: &[u8] = b"verification-ready\n";
const OUTPUT: usize = 64 * 1024;
const GRACE: Duration = Duration::from_millis(80);

// Only called while the fixed shell is blocked before the first untrusted exec.
// Check the parent and namespace IDs after obtaining a non-reusable handle.
fn pin(parent: u32, local: u32) -> Option<(u32, OwnedFd)> {
    let id = fs::read_to_string(format!("/proc/{parent}/task/{parent}/children"))
        .ok()?
        .trim()
        .parse::<i32>()
        .ok()?;
    let fd = pidfd_open(Pid::from_raw(id)?, PidfdFlags::empty()).ok()?;
    let status = fs::read_to_string(format!("/proc/{id}/status")).ok()?;
    let field = |key: &str| status.lines().find_map(|line| line.strip_prefix(key));
    if field("PPid:")?.trim().parse().ok() != Some(parent)
        || field("NSpid:")?.split_whitespace().last()?.parse().ok() != Some(local)
    {
        return None;
    }
    Some((id as u32, fd))
}

struct Tree {
    init: OwnedFd,
    command: Option<OwnedFd>,
    identity: Option<Executable>,
}
struct Executable {
    path: String,
    launcher: (u64, u64),
}
fn identity(m: &fs::Metadata) -> (u64, u64) {
    (m.dev(), m.ino())
}
fn exited(fd: &OwnedFd) -> Option<bool> {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    match poll(&mut fds, Some(&Timespec::default())).ok()? {
        0 => Some(false),
        _ if fds[0].revents().intersects(PollFlags::IN | PollFlags::HUP) => Some(true),
        _ => None,
    }
}
impl Tree {
    fn attach(child: &Child, slot: &mut Option<Tree>) -> Result<(), Error> {
        let (parent, init) = pin(child.id(), 1).ok_or(Error::Isolation)?;
        // Even if obtaining the command pidfd fails, retain the init pidfd.
        let tree = slot.insert(Self {
            init,
            command: None,
            identity: None,
        });
        #[cfg(test)]
        if trials::checkpoint(trials::Event::PinnedInit(child.id(), parent)) {
            return Err(Error::Isolation);
        }
        let (id, command) = pin(parent, 2).ok_or(Error::Isolation)?;
        let path = format!("/proc/{id}/exe");
        tree.identity = fs::metadata(&path).ok().map(|meta| Executable {
            path,
            launcher: identity(&meta),
        });
        tree.command = Some(command);
        Ok(())
    }

    fn gone(&self) -> bool {
        exited(&self.init) == Some(true)
    }

    // Physical proof of exec can disambiguate a genuine exit 126/127. Check
    // the pinned descriptor after reading /proc, in case the PID was reused.
    fn running_target(&self, target: &fs::Metadata) -> bool {
        let Some(exe) = &self.identity else {
            return false;
        };
        let expected = identity(target);
        expected != exe.launcher
            && fs::metadata(&exe.path).is_ok_and(|m| identity(&m) == expected)
            && self
                .command
                .as_ref()
                .is_some_and(|fd| exited(fd) == Some(false))
    }
}

struct Output<R> {
    stream: Option<R>,
    data: Vec<u8>,
    truncated: bool,
}
impl<R: Read> Output<R> {
    fn new(stream: Option<R>) -> Self {
        Self {
            stream,
            data: vec![],
            truncated: false,
        }
    }
    fn drain(&mut self) -> std::io::Result<()> {
        let Some(stream) = self.stream.as_mut() else {
            return Ok(());
        };
        let mut buf = [0; 8192];
        match stream.read(&mut buf) {
            Ok(0) => self.stream = None,
            Ok(n) => {
                let keep = n.min(OUTPUT - self.data.len());
                self.data.extend_from_slice(&buf[..keep]);
                self.truncated |= keep < n;
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => (),
            Err(e) => {
                self.stream = None;
                return Err(e);
            }
        }
        Ok(())
    }
    fn decode(self) -> (String, bool) {
        let mut text = String::from_utf8_lossy(&self.data).into_owned();
        let shortened = text.len() > OUTPUT;
        text.truncate(text.floor_char_boundary(OUTPUT));
        (text, self.truncated || shortened)
    }
}

fn ready(
    out: Option<&impl AsFd>,
    err: Option<&impl AsFd>,
) -> Result<(bool, bool), rustix::io::Errno> {
    let mut fds = Vec::with_capacity(2);
    if let Some(fd) = out {
        fds.push(PollFd::new(fd, PollFlags::IN))
    }
    if let Some(fd) = err {
        fds.push(PollFd::new(fd, PollFlags::IN))
    }
    poll(
        &mut fds,
        Some(&Timespec {
            tv_sec: 0,
            tv_nsec: 5_000_000,
        }),
    )?;
    let has = |n: usize| !fds[n].revents().is_empty();
    Ok((
        out.is_some() && has(0),
        err.is_some() && has(usize::from(out.is_some())),
    ))
}

struct Settlement {
    reason: Result<Status, Error>,
    since: Instant,
}

fn decide(exit: Option<ExitStatus>, stopped: bool, expired: bool) -> Option<Status> {
    if let Some(exit) = exit {
        return Some(if exit.success() {
            Status::Passed
        } else {
            Status::Failed
        });
    }
    if stopped {
        Some(Status::Cancelled)
    } else if expired {
        Some(Status::Timeout)
    } else {
        None
    }
}

pub(super) fn supervise(
    mut child: Child,
    deadline: Instant,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
    target: &fs::Metadata,
) -> Result<Effect, Error> {
    let out = Output::new(child.stdout.take());
    let err = Output::new(child.stderr.take());
    drive(child, deadline, cancel, cleanup, target, out, err)
}

// A failed gate must never degrade into an unmonitored launch.
fn admit(
    child: &mut Child,
    tree: &mut Option<Tree>,
    cancel: &Cancellation,
    deadline: Instant,
    roots: Option<&WorkspaceRoots>,
) -> Result<(), Error> {
    Tree::attach(child, tree)?;
    let mut release = || {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if Instant::now() >= deadline {
            return Err(Error::Unknown);
        }
        child
            .stdin
            .take()
            .ok_or(Error::Unknown)?
            .write_all(b"go\n")
            .map_err(|_| Error::Unknown)
    };
    if let Some(binding) = roots {
        binding.admit(None, release)
    } else {
        release()
    }
}

impl Settlement {
    fn begin(
        child: &mut Child,
        active: Option<&Tree>,
        reason: Result<Status, Error>,
        since: Instant,
    ) -> Self {
        // EOF also releases the trusted startup shell if the gate never opened.
        drop(child.stdin.take());
        if let Some(fd) = active.and_then(|t| t.command.as_ref()) {
            let _ = pidfd_send_signal(fd, Signal::TERM);
        }
        Self { reason, since }
    }

    // A stop request, signal delivery and root exit are not proof of cleanup.
    fn reap(
        &self,
        child: &mut Child,
        tree: Option<&Tree>,
        reaped: bool,
        debt: &Cancellation,
    ) -> bool {
        let elapsed = self.since.elapsed();
        if elapsed >= SETTLE {
            debt.cancel()
        }
        let gone = tree.is_none_or(Tree::gone);
        if elapsed >= GRACE {
            if let Some(active) = tree
                && !gone
            {
                let _ = pidfd_send_signal(&active.init, Signal::KILL);
            }
            if !reaped && (gone || elapsed >= GRACE + GRACE) {
                let _ = child.kill();
            }
        }
        reaped && gone
    }
}

fn drive(
    mut child: Child,
    deadline: Instant,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
    target: &fs::Metadata,
    mut out: Output<impl Read + AsFd>,
    mut err: Output<impl Read + AsFd>,
) -> Result<Effect, Error> {
    let debt = cleanup.debt;
    let mut exec_confirmed = false;
    let mut tree: Option<Tree> = None;
    let mut exit = None;
    let mut settlement = None;
    let mut failed = out.stream.is_none() || err.stream.is_none();
    loop {
        if exit.is_none() {
            match child.try_wait() {
                Ok(result) => exit = result,
                Err(_) => failed = true,
            }
        }
        if !exec_confirmed && exit.is_none() && settlement.is_none() {
            exec_confirmed = tree.as_ref().is_some_and(|t| t.running_target(target));
        }
        #[cfg(test)]
        if exec_confirmed && settlement.is_none() {
            trials::checkpoint(trials::Event::Executing(child.id(), deadline));
        }
        let now = Instant::now();
        if settlement.is_none() {
            let reason = if failed || exit.is_some_and(|s| s.code().is_none()) {
                Some(Err(Error::Unknown))
            } else if let Some(status) = decide(exit, cancel.is_cancelled(), now >= deadline) {
                Some(if tree.is_none() {
                    Err(match status {
                        Status::Cancelled => Error::Cancelled,
                        Status::Timeout => Error::Unknown,
                        _ => Error::Isolation,
                    })
                } else if !exec_confirmed
                    && matches!(exit.and_then(|code| code.code()), Some(126 | 127))
                {
                    Err(Error::Unknown)
                } else {
                    Ok(status)
                })
            } else if tree.is_none() && err.data == READY {
                err.data.clear();
                admit(&mut child, &mut tree, cancel, deadline, cleanup.roots)
                    .err()
                    .map(Err)
            } else if tree.is_none() && (!READY.starts_with(&err.data) || err.stream.is_none()) {
                Some(Err(Error::Isolation))
            } else {
                None
            };
            if let Some(reason) = reason {
                cleanup.begin(now);
                settlement = Some(Settlement::begin(
                    &mut child,
                    tree.as_ref().filter(|_| exit.is_none()),
                    reason,
                    now,
                ));
                #[cfg(test)]
                if matches!(
                    settlement.as_ref().map(|s| &s.reason),
                    Some(Ok(Status::Timeout))
                ) {
                    trials::checkpoint(trials::Event::TimeoutLocked);
                }
            }
        }
        if let Some(state) = &settlement {
            if state.reap(&mut child, tree.as_ref(), exit.is_some(), debt)
                && out.stream.is_none()
                && err.stream.is_none()
            {
                break;
            }
            if debt.is_cancelled() {
                out.stream = None;
                err.stream = None;
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        match ready(out.stream.as_ref(), err.stream.as_ref()) {
            Ok((stdout, stderr)) => {
                if stdout && out.drain().is_err() {
                    failed = true
                }
                if stderr && err.drain().is_err() {
                    failed = true
                }
            }
            Err(rustix::io::Errno::INTR) => (),
            Err(_) => {
                failed = true;
                out.stream = None;
                err.stream = None;
            }
        }
    }
    if failed || debt.is_cancelled() {
        return Err(Error::Unknown);
    }
    let status = settlement.ok_or(Error::Unknown)?.reason?;
    let (stdout, stdout_truncated) = out.decode();
    let (stderr, stderr_truncated) = err.decode();
    Ok(Effect::Checked {
        status,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::process::ExitStatusExt;

    #[test]
    fn exit_before_stop_before_timeout() {
        assert_eq!(
            decide(Some(ExitStatus::from_raw(0)), true, true),
            Some(Status::Passed)
        );
        assert_eq!(
            decide(Some(ExitStatus::from_raw(256)), true, true),
            Some(Status::Failed)
        );
        assert_eq!(decide(None, true, true), Some(Status::Cancelled));
        assert_eq!(decide(None, false, true), Some(Status::Timeout));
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
            &fs::metadata(&cmd.argv[0]).unwrap(),
            out,
            err,
        );
        assert_eq!(result, Err(Error::Unknown));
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
        assert_eq!(
            supervise(
                child,
                until(),
                &cancel,
                &mut Cleanup::new(&debt),
                &fs::metadata(&cmd.argv[0]).unwrap()
            ),
            Err(Error::Isolation)
        );
        let mut child = launcher(&cmd, dir.path()).spawn().unwrap();
        let out = Output::new(child.stdout.take());
        let err = Output::new(child.stderr.take().map(Broken));
        assert_eq!(
            drive(
                child,
                until(),
                &cancel,
                &mut Cleanup::new(&debt),
                &fs::metadata(&cmd.argv[0]).unwrap(),
                out,
                err
            ),
            Err(Error::Unknown)
        );
        let mut child = launcher(&cmd, dir.path()).spawn().unwrap();
        let out = Output::new(child.stdout.take().map(Broken));
        let err = Output::new(child.stderr.take());
        assert_eq!(
            drive(
                child,
                until(),
                &cancel,
                &mut Cleanup::new(&debt),
                &fs::metadata(&cmd.argv[0]).unwrap(),
                out,
                err
            ),
            Err(Error::Unknown)
        );
        assert!(!debt.is_cancelled());
    }
}
