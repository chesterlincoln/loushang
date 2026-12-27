//! Design only. Each step is one scripted observation, not a real process.
use super::*;

#[derive(Clone, Copy)]
enum State {
    Waiting,
    SetupFailure,
    CopyFailure,
    Rejected,
    Running,
    Exit(u8),
}
#[derive(Clone, Copy)]
enum Request {
    None,
    Cancel,
    Expire,
    Both,
}

struct History {
    first: Option<Decision>,
    program: Program,
    fault: bool,
}
impl History {
    fn step(&mut self, state: State, request: Request, fault: bool) {
        self.fault |= fault;
        let terminal = match state {
            State::SetupFailure => Some(Decision::Setup(Setup::Isolation)),
            State::CopyFailure => Some(Decision::Setup(Setup::Snapshot)),
            State::Rejected => {
                self.program = Program::Rejected(LaunchFailure::PermissionDenied);
                Some(Decision::Program)
            }
            State::Waiting => None,
            State::Running => {
                self.program = Program::Started(None);
                None
            }
            State::Exit(code) => {
                self.program = exit(code);
                Some(Decision::Program)
            }
        };
        if self.first.is_none() {
            self.first = terminal.or_else(|| request.decision(fault));
        }
    }
}

impl Request {
    fn decision(self, fault: bool) -> Option<Decision> {
        match self {
            Self::Both | Self::Cancel => Some(Decision::Stopped(CheckStop::Cancelled)),
            Self::Expire => Some(Decision::Stopped(CheckStop::Timeout)),
            Self::None if fault => Some(Decision::Supervision),
            Self::None => None,
        }
    }
}

pub(super) fn before_release(cancelled: bool, expired: bool, fault: bool) -> Option<Observation> {
    let request = match (cancelled, expired) {
        (true, true) => Request::Both,
        (true, false) => Request::Cancel,
        (false, true) => Request::Expire,
        (false, false) => Request::None,
    };
    Some(Observation {
        decision: request.decision(fault)?,
        fault,
        ..initial()
    })
}

enum Scope {
    NeverCreated,
    Possible,
    Pinned,
    Gone,
}

struct Release {
    tree: Scope,
    launcher_reaped: bool,
    watcher_released: bool,
    mounts_gone: bool,
    pipes_closed: bool,
    copy_removed: bool,
}
impl Release {
    fn proven(&self) -> bool {
        matches!(self.tree, Scope::NeverCreated | Scope::Gone)
            && self.launcher_reaped
            && self.watcher_released
            && self.mounts_gone
            && self.pipes_closed
            && self.copy_removed
    }
}

// All true fields below stand for independent evidence in the fixture.
// In particular, pipe closure does not imply a successful read or tree death.
pub(super) fn play(
    case: &str,
    o: &mut Observation,
    cancel: &Cancellation,
    debt: &Cancellation,
    owner: Option<&WorkspaceRoots>,
) -> Option<()> {
    let mut history = History {
        first: None,
        program: Program::NotAttempted,
        fault: false,
    };
    let mut proof = Release {
        tree: Scope::Gone,
        launcher_reaped: true,
        watcher_released: true,
        mounts_gone: true,
        pipes_closed: true,
        copy_removed: true,
    };
    if let Some((event, request)) = case.split_once('.') {
        let fact = match event {
            "reaped" | "eof" | "mismatch" | "attach-failed" => State::SetupFailure,
            "snapshot" => {
                proof.tree = Scope::NeverCreated;
                State::CopyFailure
            }
            "ready" => State::Waiting,
            _ => return None,
        };
        let stop = match request {
            "cancel" => Request::Cancel,
            "expire" => Request::Expire,
            "both" => Request::Both,
            _ => return None,
        };
        history.step(fact, stop, false);
    } else if !timeline(case, &mut history) {
        resources(case, &mut history, &mut proof, o)?;
    }
    if !proof.proven() {
        report_debt(debt, owner);
        // Script barrier only. The authorized control releases the test clock.
        // Only an independent later witness, not the stop, proves tree death.
        await_stop(cancel)?;
        if matches!(case, "pin-late" | "timeout-late") {
            proof.tree = Scope::Gone;
        }
        if !proof.proven() {
            return None;
        }
    }
    o.program = history.program;
    o.decision = history.first?;
    o.fault = history.fault;
    Some(())
}

fn timeline(case: &str, h: &mut History) -> bool {
    use State::*;
    let quiet = Request::None;
    let (first, second) = match case {
        "fixture-exit-tie" => (
            (Exit(0), Request::Both, false),
            (Waiting, Request::Cancel, false),
        ),
        "fixture-rejected-then-stop" => {
            ((Rejected, quiet, false), (Waiting, Request::Cancel, false))
        }
        "fixture-stop-tie" => ((Running, Request::Both, false), (Exit(0), quiet, false)),
        "fixture-timeout-then-cancel" => (
            (Running, Request::Expire, false),
            (Exit(0), Request::Cancel, false),
        ),
        "cancel-before-eof" => (
            (Waiting, Request::Cancel, false),
            (SetupFailure, quiet, false),
        ),
        "timeout-before-setup" => (
            (Waiting, Request::Expire, false),
            (SetupFailure, quiet, false),
        ),
        "fault-then-zero" | "fault-after-eof" => ((Running, quiet, true), (Exit(0), quiet, false)),
        "fault-then-one" => ((Running, quiet, true), (Exit(1), quiet, false)),
        "zero-then-fault" => ((Exit(0), quiet, false), (Exit(0), quiet, true)),
        "fault-before-cancel" => ((Running, quiet, true), (Exit(0), Request::Cancel, false)),
        "fault-at-cancel" => ((Running, Request::Cancel, true), (Exit(0), quiet, false)),
        "timeout-before-fault" => ((Running, Request::Expire, false), (Exit(0), quiet, true)),
        "retry-interrupted" => ((Running, quiet, false), (Exit(0), quiet, false)),
        _ => return false,
    };
    h.step(first.0, first.1, first.2);
    h.step(second.0, second.1, second.2);
    true
}

fn resources(case: &str, h: &mut History, p: &mut Release, o: &mut Observation) -> Option<()> {
    use State::*;
    let mut fact = SetupFailure;
    let mut stop = Request::None;
    match case {
        "no-birth" => p.tree = Scope::NeverCreated,
        "pin-lost" | "pin-late" => p.tree = Scope::Possible,
        "cancel-on-setup" | "expire-before-ready" | "timeout-late" => {
            p.tree = Scope::Possible;
            fact = Waiting;
            stop = if case == "cancel-on-setup" {
                Request::Cancel
            } else {
                Request::Expire
            };
        }
        "pipe-error" => {
            p.tree = Scope::Possible;
            o.stderr_drained = false;
        }
        "init-live" => p.tree = Scope::Pinned,
        "mount-held" => p.mounts_gone = false,
        "pipes-held" => p.pipes_closed = false,
        "copy-held" => p.copy_removed = false,
        "launcher-live" => p.launcher_reaped = false,
        "watcher-held" => p.watcher_released = false,
        _ => return None,
    }
    h.step(fact, stop, false);
    Some(())
}
