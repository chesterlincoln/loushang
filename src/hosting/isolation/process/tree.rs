//! Only the thread that spawned this blocked launcher observes its own tree.
//! Track the two trusted forks before either new process can continue.
use super::*;
use nix::{
    errno::Errno,
    libc::{
        PTRACE_EVENT_CLONE, PTRACE_EVENT_EXEC, PTRACE_EVENT_FORK, PTRACE_EVENT_STOP,
        PTRACE_EVENT_VFORK,
    },
    sys::{
        ptrace::{self, Options},
        wait::{WaitPidFlag, WaitStatus as Wait, waitpid},
    },
    unistd::Pid,
};
use rustix::process::{PidfdFlags, Signal, pidfd_open, pidfd_send_signal};
use std::os::fd::OwnedFd;

const LAUNCHER: usize = 0;
const INIT: usize = 1;
const MAIN: usize = 2;

struct Member {
    id: Pid,
    handle: Option<OwnedFd>,
    end: Option<Termination>,
    unobservable: bool,
}
impl Member {
    fn new(id: Pid) -> Self {
        let handle = rustix::process::Pid::from_raw(id.as_raw())
            .and_then(|pid| pidfd_open(pid, PidfdFlags::empty()).ok());
        Self {
            id,
            handle,
            end: None,
            unobservable: false,
        }
    }
    #[cfg(test)]
    fn simulate_pin_failure(mut self, event: trials::Event) -> Self {
        if trials::checkpoint(event) {
            self.handle = None;
        }
        self
    }

    fn waiting(&self) -> bool {
        self.end.is_none() && !self.unobservable
    }

    fn signal(&self, sig: Signal) {
        if self.end.is_none()
            && let Some(fd) = &self.handle
        {
            let _ = pidfd_send_signal(fd, sig);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Bootstrap,
    Limit,
    Gate,
    AtExec,
    Released,
    Running,
    Rejected,
}

pub(in crate::hosting::isolation) struct Tree {
    members: Vec<Member>,
    stage: Stage,
    pub program: Program,
    pub fault: bool,
    pub setup_failed: bool,
    pub lost: bool,
    activated: bool,
    #[cfg(test)]
    deferred: Option<Wait>,
}

impl Tree {
    pub fn start(child: &mut Child) -> Self {
        let id = Pid::from_raw(child.id() as i32);
        let root = Member::new(id);
        #[cfg(test)]
        let root = root.simulate_pin_failure(trials::Event::FirstHandle);
        let sent = root.handle.is_some()
            && Self::subscribe(id).is_ok()
            && child
                .stdin
                .as_mut()
                .is_some_and(|input| input.write_all(b"isolate\n").is_ok());
        // The child and both pipes exist even on refusal. Closing stdin
        // then ends the blocked shell without permitting any creation.
        Self {
            members: vec![root],
            stage: Stage::Bootstrap,
            program: Program::NotAttempted,
            fault: false,
            setup_failed: !sent,
            lost: false,
            activated: sent,
            #[cfg(test)]
            deferred: None,
        }
    }

    fn subscribe(id: Pid) -> nix::Result<()> {
        let options = Options::PTRACE_O_TRACEEXEC
            | Options::PTRACE_O_TRACECLONE
            | Options::PTRACE_O_TRACEFORK
            | Options::PTRACE_O_TRACEVFORK
            | Options::PTRACE_O_EXITKILL;
        #[cfg(test)]
        if trials::checkpoint(trials::Event::Subscribe) {
            return Err(Errno::EPERM);
        }
        ptrace::seize(id, options)
    }

    // Exhausting usable waits is not a release receipt. A lost member
    // always vetoes publication even after all other waits have completed.
    pub fn finished_waits(&self) -> bool {
        !self.members.iter().any(Member::waiting)
    }

    // Only the main wait supplies a program result. The qualified outer
    // launcher mirrors that code, including 128 + signal. The namespace
    // init may be killed while reaping descendants after publishing it.
    fn healthy(&self) -> bool {
        let end = |n: usize| self.members.get(n).and_then(|m| m.end);
        let Some(Termination::Exit(code)) = end(LAUNCHER) else {
            return false;
        };
        healthy(self.program, code, end(INIT), end(MAIN))
    }
    pub fn at_exec(&self) -> bool {
        self.stage == Stage::AtExec
    }
    pub fn ready(&self) -> bool {
        self.stage == Stage::Gate
    }
    pub fn started(&self) -> bool {
        self.stage == Stage::Running
    }
    pub fn terminal(&self) -> Option<Decision> {
        match self.program {
            Program::Started(Some(_)) | Program::Rejected(_) => Some(Decision::Program),
            Program::NotAttempted if self.setup_failed => Some(Decision::Setup(Setup::Isolation)),
            _ => None,
        }
    }

    pub fn stop(&self, force: bool) {
        if self.started() && !force {
            self.members[MAIN].signal(Signal::TERM);
        } else if let Some(init) = self.members.get(INIT) {
            init.signal(Signal::KILL);
            if let Some(main) = self.members.get(MAIN) {
                main.signal(Signal::KILL);
            }
        } else if force {
            self.members[LAUNCHER].signal(Signal::KILL);
        }
    }

    pub fn abort(&self) {
        for member in self.members.iter().rev() {
            member.signal(Signal::KILL);
        }
    }

    pub fn check_gate(&self) -> bool {
        if !self.ready() || self.members.len() != 3 {
            return false;
        }
        #[cfg(test)]
        if trials::checkpoint(trials::Event::PinnedInit(
            self.members[LAUNCHER].id.as_raw() as u32,
            self.members[INIT].id.as_raw() as u32,
        )) {
            return false;
        }
        (INIT..=MAIN).all(|index| self.local_identity(index))
    }

    fn local_identity(&self, index: usize) -> bool {
        let member = &self.members[index];
        let parent = self.members[index - 1].id;
        let Ok(status) = fs::read_to_string(format!("/proc/{}/status", member.id)) else {
            return false;
        };
        let field = |key: &str| status.lines().find_map(|line| line.strip_prefix(key));
        member.handle.is_some()
            && member.end.is_none()
            && field("PPid:").and_then(|p| p.trim().parse().ok()) == Some(parent.as_raw())
            && field("NSpid:").and_then(|p| p.split_whitespace().last()?.parse().ok())
                == Some(index)
    }

    // Resume exactly one system call in the trusted shell. A failing execve
    // is held at syscall return and killed, never resumed into shell fallback.
    pub fn release(&mut self) -> Result<(), Error> {
        ptrace::syscall(self.members[MAIN].id, None).map_err(|_| Error::Unknown)?;
        self.stage = Stage::Released;
        self.program = Program::Unconfirmed;
        Ok(())
    }

    // After the common deadline the caller closes pipes and handles the copy
    // first. The original owner still waits for the same recorded identities.
    pub fn reap(mut self, observation: &mut Observation) -> Option<()> {
        while !self.finished_waits() {
            self.progress();
            std::thread::sleep(Duration::from_millis(30));
        }
        self.confirm(observation)
    }

    pub fn confirm(&self, observation: &mut Observation) -> Option<()> {
        if self.lost || !self.finished_waits() {
            return None;
        }
        observation.program = self.program;
        observation.fault |= self.fault || !self.healthy();
        Some(())
    }

    pub fn progress(&mut self) {
        self.abort();
        self.sample();
    }

    pub fn sample(&mut self) {
        for index in 0..self.members.len() {
            if !self.members[index].waiting() {
                continue;
            }
            self.observe(index);
        }
    }

    fn wait(&mut self, index: usize) -> nix::Result<Wait> {
        let id = self.members[index].id;
        #[cfg(test)]
        if index == LAUNCHER {
            return self.launcher_wait(id);
        }
        let status = waitpid(id, Some(WaitPidFlag::WNOHANG))?;
        #[cfg(test)]
        if matches!(status, Wait::Exited(..) | Wait::Signaled(..))
            && trials::checkpoint(trials::Event::MemberWaitLost(index))
        {
            return Err(Errno::ECHILD);
        }
        Ok(status)
    }

    #[cfg(test)]
    fn launcher_wait(&mut self, id: Pid) -> nix::Result<Wait> {
        if self.setup_failed && trials::checkpoint(trials::Event::HoldLauncher) {
            return Ok(Wait::StillAlive);
        }
        if (!self.activated || self.started()) && trials::checkpoint(trials::Event::WaitFault) {
            return Err(Errno::EIO);
        }
        let status = match self.deferred.take() {
            Some(wait) => wait,
            None => waitpid(id, Some(WaitPidFlag::WNOHANG))?,
        };
        self.launcher_exit(id, status)
    }

    #[cfg(test)]
    fn launcher_exit(&mut self, id: Pid, status: Wait) -> nix::Result<Wait> {
        if !matches!(status, Wait::Exited(..)) {
            return Ok(status);
        }
        if trials::checkpoint(trials::Event::LauncherZero) {
            return Ok(Wait::Exited(id, 0));
        }
        if trials::checkpoint(trials::Event::LauncherExit) {
            return Ok(Wait::Exited(id, 1));
        }
        if trials::checkpoint(trials::Event::WaitLost) {
            return Err(Errno::ECHILD);
        }
        // Hold an actual exit until the next poll with both pipes drained.
        // A live launcher can itself keep both pipes open.
        if trials::checkpoint(trials::Event::DelayExit) {
            self.deferred = Some(status);
            return Ok(Wait::StillAlive);
        }
        Ok(status)
    }

    fn observe(&mut self, index: usize) {
        match self.wait(index) {
            Ok(Wait::StillAlive) | Err(Errno::EINTR) => (),
            Ok(Wait::Exited(_, n)) => self.ended(index, Termination::Exit(n as u8)),
            Ok(Wait::Signaled(_, sig, _)) => self.ended(index, Termination::Signal(sig as u8)),
            Ok(event) => {
                if self.event(index, event).is_err() {
                    self.fault = true;
                }
            }
            Err(error) => self.wait_failed(index, error),
        }
    }

    fn wait_failed(&mut self, index: usize, error: Errno) {
        self.fault = true;
        // A failed wait need not have consumed a status. Keep waiting on
        // the same child, unless the kernel reports loss of that relation.
        if error == Errno::ECHILD {
            self.members[index].unobservable = true;
            self.lost = true;
        }
        // EINVAL can also be an undecodable wait status. If creation
        // was enabled but is not fully accounted for, retain the fence.
        if error == Errno::EINVAL && self.activated && self.members.len() <= MAIN {
            self.lost = true;
        }
    }

    fn ended(&mut self, index: usize, end: Termination) {
        #[cfg(test)]
        trials::checkpoint(trials::Event::Terminal(index, end));
        self.members[index].end = Some(end);
        // No remaining stop authority is needed for a collected member.
        self.members[index].handle = None;
        if index == MAIN && matches!(self.program, Program::Started(_)) {
            self.program = Program::Started(Some(end));
        }
        if index == MAIN && self.stage == Stage::Released {
            self.fault = true;
        }
        if matches!(self.program, Program::NotAttempted) {
            self.setup_failed = true;
        }
        if index == LAUNCHER && matches!(end, Termination::Signal(_)) {
            // A fatal stop can overtake a creation event in the outer launcher.
            self.lost |= self.activated && self.members.len() == 1;
            self.fault |= !matches!(self.program, Program::NotAttempted);
        }
    }

    fn event(&mut self, index: usize, event: Wait) -> nix::Result<()> {
        match event {
            Wait::PtraceEvent(
                _,
                _,
                PTRACE_EVENT_FORK | PTRACE_EVENT_VFORK | PTRACE_EVENT_CLONE,
            ) => self.birth(index).and_then(|()| self.resume(index, None)),
            Wait::PtraceEvent(_, _, PTRACE_EVENT_EXEC) => {
                self.image(index).and_then(|()| self.resume(index, None))
            }
            Wait::PtraceEvent(_, _, PTRACE_EVENT_STOP) => self.resume(index, None),
            Wait::PtraceSyscall(_) if index == MAIN => {
                if self.exec_boundary(self.members[index].id)? {
                    Ok(())
                } else {
                    self.resume(index, None)
                }
            }
            Wait::Stopped(_, sig) => self.resume(index, Some(sig)),
            _ => Err(Errno::EIO),
        }
    }

    fn resume(&self, index: usize, signal: Option<nix::sys::signal::Signal>) -> nix::Result<()> {
        let id = self.members[index].id;
        if index == MAIN && matches!(self.stage, Stage::Gate | Stage::Released) {
            ptrace::syscall(id, signal)
        } else {
            ptrace::cont(id, signal)
        }
    }

    fn birth(&mut self, parent: usize) -> nix::Result<()> {
        // Until the kernel creation record has been accepted, assume another
        // private tree may exist. Never infer absence from a missed handle.
        let prior_gap = self.lost;
        self.lost = true;
        let raw = ptrace::getevent(self.members[parent].id)?;
        let id = i32::try_from(raw).map_err(|_| Errno::EIO)?;
        if id <= 1 || self.members.len() != parent + 1 || parent >= MAIN {
            return Err(Errno::EIO);
        }
        let new = Member::new(Pid::from_raw(id));
        #[cfg(test)]
        let new = new.simulate_pin_failure(trials::Event::MemberHandle(
            parent + 1,
            self.members[parent].id.as_raw() as u32,
            id as u32,
        ));
        self.members.push(new);
        self.lost = prior_gap;
        #[cfg(test)]
        if trials::checkpoint(trials::Event::Birth(parent + 1)) {
            self.lost = true;
            self.setup_failed = true;
        }
        if self.members[parent + 1].handle.is_none()
            || !image_matches(self.members[parent].id, "/usr/bin/bwrap")
        {
            self.setup_failed = true;
        }
        Ok(())
    }

    fn after_exec(id: Pid) -> nix::Result<()> {
        #[cfg(test)]
        if trials::checkpoint(trials::Event::AfterExec) {
            return Err(Errno::EIO);
        }
        ptrace::setoptions(id, Options::PTRACE_O_EXITKILL)
    }

    fn image(&mut self, index: usize) -> nix::Result<()> {
        let id = self.members[index].id;
        if index == LAUNCHER {
            // Seize may still observe the tail of the blocked shell exec.
            // Both creation records independently verify the bwrap image.
            return Ok(());
        }
        if index != MAIN {
            return Err(Errno::EIO);
        }
        match self.stage {
            Stage::Bootstrap if image_matches(id, "/usr/bin/prlimit") => self.stage = Stage::Limit,
            Stage::Limit if image_matches(id, "/usr/bin/sh") => {
                ptrace::setoptions(
                    id,
                    Options::PTRACE_O_TRACEEXEC
                        | Options::PTRACE_O_TRACESYSGOOD
                        | Options::PTRACE_O_EXITKILL,
                )?;
                self.stage = Stage::Gate;
            }
            Stage::Released => {
                // Commit the kernel fact before the fallible policy update.
                self.program = Program::Started(None);
                self.stage = Stage::Running;
                Self::after_exec(id)?;
            }
            _ => return Err(Errno::EIO),
        };
        Ok(())
    }

    #[cfg(target_arch = "x86_64")]
    fn exec_boundary(&mut self, id: Pid) -> nix::Result<bool> {
        let regs = ptrace::getregs(id)?;
        if regs.orig_rax != nix::libc::SYS_execve as u64 {
            return Ok(false);
        }
        match self.stage {
            Stage::Gate if regs.rax as i64 == 0 => return Ok(false), // tail of the trusted gate image switch
            Stage::Gate if regs.rax as i64 == -i64::from(nix::libc::ENOSYS) => {
                self.stage = Stage::AtExec
            }
            Stage::Released => {
                let errno = -(regs.rax as i64);
                self.program = Program::Rejected(rejection(errno)?);
                self.stage = Stage::Rejected;
            }
            _ => return Err(Errno::EIO),
        }
        Ok(true)
    }
    #[cfg(not(target_arch = "x86_64"))]
    fn exec_boundary(&mut self, _: Pid) -> nix::Result<bool> {
        Err(Errno::ENOSYS)
    }
}

// After a rejected exec the main wait belongs to the fixed gate.
// Its signal must never be reported as the requested program's end.
fn healthy(
    program: Program,
    code: u8,
    init: Option<Termination>,
    main: Option<Termination>,
) -> bool {
    use Termination::Signal;
    match program {
        Program::Rejected(_) => (code, init, main) == (137, Some(Signal(9)), Some(Signal(9))),
        Program::Started(Some(end)) => main == Some(end) && mirrored(code, init, end),
        Program::NotAttempted => code != 0 && setup_exit(code, init, main),
        Program::Unconfirmed | Program::Started(None) => false,
    }
}

fn setup_exit(code: u8, init: Option<Termination>, main: Option<Termination>) -> bool {
    match (init, main) {
        (None, None) => true,
        (Some(end), None) => exit_code(end) == code,
        (Some(_), Some(end)) => mirrored(code, init, end),
        (None, Some(_)) => false,
    }
}

fn mirrored(code: u8, init: Option<Termination>, main: Termination) -> bool {
    exit_code(main) == code
        && (init == Some(Termination::Signal(9)) || init == Some(Termination::Exit(code)))
}
fn exit_code(end: Termination) -> u8 {
    match end {
        Termination::Exit(n) => n,
        Termination::Signal(n) => 128 + n,
    }
}

fn image_matches(id: Pid, path: &str) -> bool {
    use std::os::unix::fs::MetadataExt;
    let (Ok(image), Ok(expected)) = (fs::metadata(format!("/proc/{id}/exe")), fs::metadata(path))
    else {
        return false;
    };
    (image.dev(), image.ino()) == (expected.dev(), expected.ino())
}

#[cfg(target_arch = "x86_64")]
fn rejection(errno: i64) -> nix::Result<LaunchFailure> {
    Ok(match errno as i32 {
        nix::libc::ENOENT => LaunchFailure::NotFound,
        nix::libc::EACCES | nix::libc::EPERM => LaunchFailure::PermissionDenied,
        nix::libc::ENOEXEC => LaunchFailure::InvalidFormat,
        _ if (1..=4095).contains(&errno) => LaunchFailure::Other,
        _ => return Err(Errno::EIO),
    })
}

#[test]
fn completed_wait_releases_the_handle_before_directory_cleanup() {
    let root = tempfile::tempdir().unwrap();
    let command = Command {
        argv: vec!["/usr/bin/true".into()],
        timeout: Duration::from_secs(3),
    };
    let mut child = launcher(&command, root.path()).spawn().unwrap();
    trials::install(Some(Box::new(|e| matches!(e, trials::Event::Subscribe))));
    let mut tree = Tree::start(&mut child);
    trials::install(None);
    assert!(tree.setup_failed);
    assert!(tree.members[LAUNCHER].handle.is_some());
    drop(child.stdin.take());
    let until = Instant::now() + command.timeout;
    while !tree.finished_waits() {
        assert!(Instant::now() < until);
        tree.sample();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(tree.members[LAUNCHER].end.is_some());
    assert!(tree.members[LAUNCHER].handle.is_none());
}

#[test]
fn rejection_requires_the_fixed_gate_and_both_supervisor_results() {
    use Termination::{Exit, Signal};
    let rejected = Program::Rejected(LaunchFailure::InvalidFormat);
    let ends = [
        None,
        Some(Exit(0)),
        Some(Exit(1)),
        Some(Exit(137)),
        Some(Signal(9)),
        Some(Signal(15)),
    ];
    let mut accepted = vec![];
    for code in 0..=255 {
        for init in ends {
            for main in ends {
                if healthy(rejected, code, init, main) {
                    accepted.push((code, init, main));
                }
            }
        }
    }
    assert_eq!(accepted, [(137, Some(Signal(9)), Some(Signal(9)))]);
}

#[test]
fn terminal_evidence_depends_on_which_stage_was_reached() {
    use Termination::{Exit, Signal};
    let zero = Some(Exit(0));
    let one = Some(Exit(1));
    let kill = Some(Signal(9));
    let term = Some(Signal(15));
    let before = Program::NotAttempted;
    let started = Program::Started;
    for (program, code, init, main, valid) in [
        (before, 1, None, None, true),
        (before, 0, None, None, false),
        (before, 1, one, None, true),
        (before, 1, None, one, false),
        (before, 137, kill, kill, true),
        (before, 1, one, one, true),
        (before, 0, kill, kill, false),
        (Program::Unconfirmed, 0, zero, zero, false),
        (started(None), 0, zero, zero, false),
        (started(zero), 0, kill, zero, true),
        (started(zero), 0, one, zero, false),
        (started(zero), 0, zero, one, false),
        (started(term), 143, Some(Exit(143)), term, true),
        (started(term), 143, Some(Exit(143)), Some(Exit(143)), false),
    ] {
        assert_eq!(
            healthy(program, code, init, main),
            valid,
            "{program:?} {code} {init:?} {main:?}"
        );
    }
}
