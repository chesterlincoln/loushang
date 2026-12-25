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
    operation: Operation,
    version: String,
    preview: String,
}
impl Plan {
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
mod prototype;
pub use prototype::Workspace;

/// Keep diff lines but neutralize terminal controls and bidi overrides.
fn visible(s: &str) -> String {
    let mut result = String::new();
    for c in s.chars() {
        if c == '\\' {
            result.push_str("\\\\");
        } else if c != '\n'
            && (c.is_control()
                || matches!(c,'\u{061c}'|'\u{200e}'|'\u{200f}'|'\u{2028}'|'\u{2029}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        {
            result.extend(c.escape_unicode());
        } else {
            result.push(c);
        }
    }
    result
}
