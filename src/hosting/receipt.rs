//! A terminal observation is distinct from an eligible normal exit.
use super::*;

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum LaunchFailure {
    NotFound,
    PermissionDenied,
    InvalidFormat,
    Other,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Termination {
    Exit(u8),
    Signal(u8),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Program {
    NotAttempted,
    Rejected(LaunchFailure),
    Unconfirmed,
    Started(Option<Termination>),
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Setup {
    Snapshot,
    Isolation,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cleanup {
    OnTime,
    Late,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckOutcome {
    Exited(u8),
    Signalled(u8),
    LaunchFailed(LaunchFailure),
    Unavailable(Setup),
    Cancelled,
    Timeout,
    Unknown,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckStop {
    Cancelled,
    Timeout,
}

pub(super) enum Decision {
    Supervision,
    Program,
    Stopped(CheckStop),
    Setup(Setup),
}

pub(super) struct Observation {
    pub program: Program,
    pub fault: bool,
    pub decision: Decision,
    pub stdout_drained: bool,
    pub stderr_drained: bool,
    pub stdout: (String, bool),
    pub stderr: (String, bool),
}

pub struct CheckReceipt {
    plan: Plan,
    command: Command,
    observed: Observation,
    cleanup: Cleanup,
}

impl std::fmt::Debug for CheckReceipt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckReceipt")
            .field("outcome", &self.outcome())
            .field("cleanup", &self.cleanup)
            .finish_non_exhaustive()
    }
}

impl CheckReceipt {
    pub(super) fn new(
        plan: Plan,
        command: Command,
        observed: Observation,
        cleanup: Cleanup,
    ) -> Self {
        Self {
            plan,
            command,
            observed,
            cleanup,
        }
    }

    pub(super) fn late(&mut self) {
        self.cleanup = Cleanup::Late;
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    pub fn command(&self) -> &Command {
        &self.command
    }
    pub fn program(&self) -> Program {
        self.observed.program
    }
    /// The first registered stop survives late cleanup.
    pub fn stop_reason(&self) -> Option<CheckStop> {
        match self.observed.decision {
            Decision::Stopped(reason) => Some(reason),
            _ => None,
        }
    }
    pub fn cleanup(&self) -> Cleanup {
        self.cleanup
    }
    /// False means the retained prefix may be incomplete even without truncation.
    pub fn stdout_drained(&self) -> bool {
        self.observed.stdout_drained
    }
    pub fn stderr_drained(&self) -> bool {
        self.observed.stderr_drained
    }
    pub fn stdout(&self) -> (&str, bool) {
        (&self.observed.stdout.0, self.observed.stdout.1)
    }
    pub fn stderr(&self) -> (&str, bool) {
        (&self.observed.stderr.0, self.observed.stderr.1)
    }

    /// Only Exited proves a normal result. Counts neither wrapper status nor output.
    pub fn outcome(&self) -> CheckOutcome {
        use CheckOutcome::*;
        use Program::*;
        if self.incomplete() {
            return Unknown;
        }
        match (&self.observed.decision, self.program()) {
            (Decision::Program, Started(Some(Termination::Exit(n)))) => Exited(n),
            (Decision::Program, Started(Some(Termination::Signal(n)))) => Signalled(n),
            (Decision::Program, Rejected(f)) => LaunchFailed(f),
            (Decision::Setup(stage), NotAttempted) => Unavailable(*stage),
            (Decision::Stopped(CheckStop::Cancelled), _) => Cancelled,
            (Decision::Stopped(CheckStop::Timeout), _) => Timeout,
            _ => Unknown,
        }
    }

    fn incomplete(&self) -> bool {
        use Program::*;
        self.observed.fault
            || self.cleanup == Cleanup::Late
            || !self.stdout_drained()
            || !self.stderr_drained()
            || matches!(self.program(), Unconfirmed | Started(None))
    }

    pub(super) fn status(&self) -> Result<Status, Error> {
        use CheckOutcome::*;
        let status = match (self.outcome(), self.program()) {
            (Exited(0), _) => Status::Passed,
            (Exited(_), _) => Status::Failed,
            (Cancelled, Program::Started(_)) => Status::Cancelled,
            (Timeout, Program::Started(_)) => Status::Timeout,
            (Cancelled, Program::NotAttempted | Program::Rejected(_)) => {
                return Err(Error::Cancelled);
            }
            (LaunchFailed(_) | Unavailable(Setup::Isolation), _) => return Err(Error::Isolation),
            (Unavailable(Setup::Snapshot), _) => return Err(Error::Io),
            _ => return Err(Error::Unknown),
        };
        Ok(status)
    }

    pub(super) fn legacy(self) -> Result<Effect, Error> {
        let status = self.status()?;
        let (stdout, stdout_truncated) = self.observed.stdout;
        let (stderr, stderr_truncated) = self.observed.stderr;
        Ok(Effect::Checked {
            status,
            stdout,
            stderr,
            stdout_truncated,
            stderr_truncated,
        })
    }
}

impl Observation {
    pub(super) fn new(decision: Decision, program: Program) -> Self {
        Self {
            program,
            decision,
            fault: false,
            stdout_drained: true,
            stderr_drained: true,
            stdout: Default::default(),
            stderr: Default::default(),
        }
    }

    #[cfg(test)]
    pub(super) fn normal_exit(code: u8) -> Self {
        Self::new(
            Decision::Program,
            Program::Started(Some(Termination::Exit(code))),
        )
    }
}
