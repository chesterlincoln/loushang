//! A read-only view for a trusted host, independent of the live writer.
use super::{Action, Binding, Entry, Error, Session, State, storage};
use std::path::Path;

/// One complete visible version. Contains sensitive history. Never send to a client.
pub struct SessionSnapshot {
    pub(super) managed_from: Option<u64>,
    pub(super) ancestry: Vec<super::Ancestor>,
    pub(super) binding: Binding,
    pub(super) state: State,
    pub(super) entries: Vec<Entry>,
}

impl SessionSnapshot {
    pub(super) fn references_inputs(&self) -> bool {
        self.entries
            .iter()
            .any(|e| matches!(e.action, Action::Input(_)))
    }
    pub fn binding(&self) -> &Binding {
        &self.binding
    }

    /// Recorded state, before any recovery. Pending or Executing grants no authority.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Number of records visible in this version.
    pub fn revision(&self) -> u64 {
        self.entries.len() as u64
    }

    /// Entries strictly after a known sequence. Zero starts at the first entry.
    pub fn since(&self, cursor: u64) -> Result<&[Entry], Error> {
        super::after(&self.entries, cursor)
    }

    /// Match an operation exactly. Compare the whole action before reconciling.
    pub fn find(&self, op: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.op == op)
    }
}

impl Session {
    /// Read without taking the writer lock, creating files, or recovering a session.
    ///
    /// Provide an existing private directory owned by the current user. Linux
    /// openat2 must be available. A symlink anywhere in its path is denied.
    /// Unlike [Session::open], absence returns `Ok(None)`. Retry [Error::Busy] on
    /// concurrent initialization or replacement. Visibility is not proof that a writer
    /// has finished syncing or that an external effect has happened.
    /// Check directory access for [Error::Denied] and storage health for [Error::Io].
    pub fn inspect(
        dir: impl AsRef<Path>,
        binding: &Binding,
    ) -> Result<Option<SessionSnapshot>, Error> {
        storage::inspect(dir.as_ref(), binding)?
            .map(Self::snapshot)
            .transpose()
    }
}
