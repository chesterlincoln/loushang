//! The launcher is blocked before namespace creation. The trusted gate is
//! stopped at its first execve before user code can run.
use super::*;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use std::{
    io::{Read, Write},
    os::fd::AsFd,
    process::Child,
};
mod tree;
pub(super) use tree::Tree;
const READY: &[u8] = b"verification-ready\n";
const OUTPUT: usize = 64 * 1024;
const GRACE: Duration = Duration::from_millis(80);

pub(super) fn supported() -> bool {
    use sha2::{Digest, Sha256};
    // Closed launch profile. A changed launcher must first be requalified
    // for the observed fork order, namespace layout and exec gate.
    cfg!(target_arch = "x86_64")
        && [
            (
                "/usr/bin/bwrap",
                "5d1f77a455d3a5cc1a45bdbf2e23b89cbd7b33e640dd9ae3b5ce2573d133889e",
            ),
            (
                "/usr/bin/prlimit",
                "f77c5c579c1f6affda4dde7a0e96fe2380f3a703717c8def2bf4743ee9087963",
            ),
            (
                "/usr/bin/sh",
                "c626229526bb58ec2d0f585f3c3ae1412e6f973b4353385042d11c38d8426917",
            ),
        ]
        .iter()
        .all(|(path, digest)| {
            fs::read(path).is_ok_and(|bytes| format!("{:x}", Sha256::digest(bytes)) == *digest)
        })
}

struct Output<R> {
    stream: Option<R>,
    data: Vec<u8>,
    truncated: bool,
    broken: bool,
}
impl<R: Read> Output<R> {
    fn new(stream: Option<R>) -> Self {
        Self {
            data: vec![],
            truncated: false,
            broken: stream.is_none(),
            stream,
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
                self.broken = true;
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
    preparing: bool,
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
    poll_ready(&mut fds, preparing)?;
    let has = |n: usize| !fds[n].revents().is_empty();
    Ok((
        out.is_some() && has(0),
        err.is_some() && has(usize::from(out.is_some())),
    ))
}

fn poll_ready(fds: &mut [PollFd<'_>], preparing: bool) -> rustix::io::Result<usize> {
    #[cfg(test)]
    if !preparing && fds.is_empty() && trials::checkpoint(trials::Event::Drained) {
        return Err(rustix::io::Errno::IO);
    }
    poll(
        fds,
        Some(&Timespec {
            tv_sec: 0,
            tv_nsec: if preparing { 100_000 } else { 3_000_000 },
        }),
    )
}

pub(super) fn supervise(
    mut child: Child,
    deadline: Instant,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
) -> Option<Observation> {
    let out = Output::new(child.stdout.take());
    let err = Output::new(child.stderr.take());
    drive(child, deadline, cancel, cleanup, out, err)
}

fn first(
    terminal: Option<Decision>,
    cancelled: bool,
    expired: bool,
    fault: bool,
) -> Option<Decision> {
    terminal.or(if cancelled {
        Some(Decision::Stopped(CheckStop::Cancelled))
    } else if expired {
        Some(Decision::Stopped(CheckStop::Timeout))
    } else if fault {
        Some(Decision::Supervision)
    } else {
        None
    })
}

fn permit(
    tree: &mut Tree,
    roots: Option<&WorkspaceRoots>,
    cancel: &Cancellation,
    deadline: Instant,
) -> Option<Decision> {
    let mut cancelled = cancel.is_cancelled();
    let mut resume = || {
        #[cfg(test)]
        let fault = trials::checkpoint(trials::Event::FinalPermit(deadline));
        cancelled = cancel.is_cancelled();
        #[cfg(test)]
        if fault {
            return Err(Error::Io);
        }
        let stop = first(None, cancelled, Instant::now() >= deadline, false);
        if stop.is_none() {
            tree.release()?;
        }
        Ok(stop)
    };
    let result = match roots {
        Some(binding) => binding.admit(None, resume),
        None => resume(),
    };
    match result {
        Ok(decision) => decision,
        Err(Error::Conflict) => Some(Decision::Stopped(CheckStop::Cancelled)),
        Err(_) => {
            tree.fault = true;
            first(None, cancelled, Instant::now() >= deadline, true)
        }
    }
}

fn gate(child: &mut Child, tree: &mut Tree, err: &mut Output<impl Read>) {
    if child.stdin.is_none() {
        return;
    }
    if !READY.starts_with(&err.data) || (err.stream.is_none() && !err.broken) {
        tree.setup_failed = true;
    } else if err.data == READY {
        err.data.clear();
        if !tree.check_gate() {
            tree.setup_failed = true;
            return;
        }
        if child
            .stdin
            .take()
            .is_none_or(|mut input| input.write_all(b"go\n").is_err())
        {
            tree.fault = true;
        }
    }
}

fn drive(
    mut child: Child,
    deadline: Instant,
    cancel: &Cancellation,
    cleanup: &mut Cleanup<'_>,
    out: Output<impl Read + AsFd>,
    err: Output<impl Read + AsFd>,
) -> Option<Observation> {
    let mut tree = Tree::start(&mut child);
    let mut streams = Streams { out, err };
    let (decision, since) = loop {
        if let Some(terminal) = tree.terminal() {
            break (terminal, Instant::now());
        }
        tree.sample();
        gate(&mut child, &mut tree, &mut streams.err);
        #[cfg(test)]
        if tree.started() {
            trials::checkpoint(trials::Event::Executing(child.id(), deadline));
        }
        streams.check(&mut tree);
        let reason = first(
            tree.terminal(),
            cancel.is_cancelled(),
            Instant::now() >= deadline,
            tree.fault,
        );
        let decision = reason.or_else(|| {
            if tree.at_exec() {
                permit(&mut tree, cleanup.roots, cancel, deadline)
            } else {
                None
            }
        });
        if let Some(decision) = decision {
            break (decision, Instant::now());
        }
        streams.pump(&mut tree);
    };
    cleanup.begin(since);
    drop(child.stdin.take());
    if !matches!(decision, Decision::Program) || matches!(tree.program, Program::Rejected(_)) {
        tree.stop(false);
    }
    #[cfg(test)]
    if matches!(decision, Decision::Stopped(CheckStop::Timeout)) {
        trials::checkpoint(trials::Event::TimeoutLocked);
    }
    streams.settle(tree, since, decision, cleanup)
}

struct Streams<O, E> {
    out: Output<O>,
    err: Output<E>,
}

impl<O: Read + AsFd, E: Read + AsFd> Streams<O, E> {
    fn drained(&self) -> bool {
        self.out.stream.is_none() && self.err.stream.is_none()
    }

    fn check(&self, tree: &mut Tree) {
        tree.fault |= self.out.broken || self.err.broken;
    }

    fn pump(&mut self, tree: &mut Tree) {
        match ready(
            !tree.started(),
            self.out.stream.as_ref(),
            self.err.stream.as_ref(),
        ) {
            Ok((stdout, stderr)) => {
                if stdout {
                    let _ = self.out.drain();
                }
                if stderr {
                    let _ = self.err.drain();
                }
            }
            Err(rustix::io::Errno::INTR) => (),
            Err(_) => {
                tree.fault = true;
                self.out.broken |= self.out.stream.take().is_some();
                self.err.broken |= self.err.stream.take().is_some();
            }
        }
    }

    fn settle(
        mut self,
        mut tree: Tree,
        since: Instant,
        decision: Decision,
        cleanup: &mut Cleanup<'_>,
    ) -> Option<Observation> {
        while !tree.finished_waits() || !self.drained() {
            let elapsed = since.elapsed();
            if elapsed >= GRACE {
                tree.stop(true);
            }
            if elapsed >= GRACE * 2 {
                tree.abort();
            }
            if elapsed >= SETTLE {
                cleanup.debt.cancel();
                self.out.broken |= self.out.stream.is_some();
                self.err.broken |= self.err.stream.is_some();
                break;
            }
            self.pump(&mut tree);
            tree.sample();
            self.check(&mut tree);
        }
        let mut observation = Observation {
            program: tree.program,
            decision,
            fault: tree.fault,
            stdout_drained: !self.out.broken,
            stderr_drained: !self.err.broken,
            stdout: self.out.decode(),
            stderr: self.err.decode(),
        };
        if tree.finished_waits() {
            tree.confirm(&mut observation)?;
        } else {
            cleanup.reaping = Some(tree);
        }
        Some(observation)
    }
}
#[cfg(test)]
mod tests;
