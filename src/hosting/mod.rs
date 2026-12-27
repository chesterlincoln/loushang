//! Explicit workspaces and bounded, non-interactive verification.
use std::{collections::BTreeMap, time::Duration};
pub use tokio_util::sync::CancellationToken as Cancellation;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grant {
    pub path: String,
    pub writable: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub argv: Vec<String>,
    pub timeout: Duration,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Operation {
    Write { path: String, text: String },
    Check,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Passed,
    Failed,
    Timeout,
    Cancelled,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Written {
        before: String,
        after: String,
        diff: String,
    },
    Checked {
        status: Status,
        stdout: String,
        stderr: String,
        stdout_truncated: bool,
        stderr_truncated: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A check awaits collection, or live owners still hold the workspace binding.
    Busy,
    Denied,
    Conflict,
    Limit,
    Io,
    Unknown,
    Isolation,
    Cancelled,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "workspace {self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Debug)]
pub struct Plan {
    fingerprint: String,
    operation: Operation,
    version: String,
    preview: String,
}
impl Plan {
    /// Exact input fingerprint captured by this plan, checked again at execution.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn preview(&self) -> &str {
        &self.preview
    }
    pub fn operation(&self) -> &Operation {
        &self.operation
    }
}
mod check;
mod receipt;
pub use receipt::*;
mod isolation;
#[cfg(test)]
mod trials;
pub use check::Check;
mod workspace;
pub use workspace::{
    InitError, StateLease, Workspace, WorkspaceRoots, create, discovery, edit, git,
};

/// Keep diff lines but neutralize terminal controls and bidi overrides.
fn visible(s: &str) -> String {
    let mut result = String::new();
    for c in s.chars() {
        if c == '\\' {
            result.push_str("\\\\");
        } else if c != '\n' && (c.is_control() || c.escape_debug().len() > 2) {
            result.extend(c.escape_unicode());
        } else {
            result.push(c);
        }
    }
    result
}
