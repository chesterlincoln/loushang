//! Trusted single-writer session core. Public clients use AppHost, never this log.
use std::collections::{HashSet, VecDeque};

// Session and queue files share the same portable identifier alphabet.
// Uniqueness and authority are checked in their respective domains.
fn valid_id(id: &str) -> bool {
    (1..=96).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub session: String,
    pub product: String,
    pub workspace: String,
    pub model: String,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    /// A local admission reference. Requires the validated queue for its text.
    Input(inputs::InputCommit),
    /// Title change recorded by Session::rename. Not a model message.
    Rename {
        expected: u64,
        name: String,
    },
    Begin {
        prompt: String,
    },
    Assistant {
        text: String,
        calls: Vec<String>,
    },
    Observe {
        call: String,
        content: String,
        failed: bool,
    },
    Propose {
        call: String,
        summary: String,
        version: String,
        expires: u64,
    },
    Decide {
        proposal: u64,
        approve: bool,
        version: String,
        now: u64,
    },
    Result {
        call: String,
        content: String,
        failed: bool,
    },
    Finish {
        success: bool,
        reason: String,
    },
    Interrupt,
    /// One user observation. Never a statement about execution.
    Note {
        note: String,
    },
    /// Readable in history. Only verified manual or custodial settlement may append this.
    Settled {
        decision: u64,
        call: String,
        outcome: Disposition,
    },
    /// Legacy v1 historical record. Read-only.
    Resolve {
        note: String,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Idle,
    Running,
    Pending(u64),
    Executing(String),
    Unresolved(String),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Receipt {
    pub sequence: u64,
    pub fresh: bool,
    authorized: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub sequence: u64,
    pub op: String,
    pub action: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Conflict,
    Invalid,
    State,
    Expired,
    Stale,
    Capacity,
    Busy,
    Denied,
    Io,
    Corrupt,
    Binding,
    Version,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "session {self:?}")
    }
}
impl std::error::Error for Error {}

pub mod children;
pub mod context;
pub mod continuation;
pub mod custody;
pub mod discovery;
pub mod execution_audit;
mod first;
pub use first::FirstAdmission;
mod identity;
mod inspection;
mod progress;
pub use progress::HistoryCheckpoint;
mod reply;
pub use reply::ReplyAnchor;
pub mod managed;
pub mod model_input;
pub mod registry;
pub mod review_window;
pub mod run_view;
mod session;
mod storage;
pub mod tools;
pub use inspection::SessionSnapshot;
pub use session::{Confirmation, Execution, ExecutionRecovery, Session, inputs};
pub use storage::{
    Ancestor, ForkPoint, ResumeSelection, Retirement, SessionDirectory, SessionSummary, retention,
};

/// Verified termination or proof of no start. Confirmation and settlement
/// additionally require independent proof of all resource cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Disposition {
    NotStarted,
    Succeeded,
    Failed,
    Cancelled,
}

fn after(entries: &[Entry], cursor: u64) -> Result<&[Entry], Error> {
    let start = usize::try_from(cursor).map_err(|_| Error::Invalid)?;
    entries.get(start..).ok_or(Error::Invalid)
}

impl Receipt {
    /// True only for an approval newly committed by this call.
    pub fn permits_execution(&self) -> bool {
        self.authorized
    }
}
pub mod governance;
pub mod plugins;
mod runtime;
pub mod work;
