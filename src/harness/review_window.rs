//! Read-only inspection of a short, private, single-root session history.
//!
//! The trusted host must authorize the operator for the full history, check
//! the destination and keep the absolute directory and its parents stable.
//! Use a worker thread. Both calls read the full log synchronously.
//! Never expose the reader, candidate or history to plugins or remote clients.
use super::{
    Binding, Entry, Error, Session, SessionSnapshot,
    context::reduction::{self, Cancellation, Coordinator},
};
use std::{path::PathBuf, sync::Arc};

mod plan;
#[cfg(test)]
mod tests;

/// No history was delivered. A failed confirmation consumes the candidate.
#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    /// Revoked reader or candidate from another instance.
    Access,
    Aborted,
    /// The log changed. Check access again before preparing another view.
    Changed,
    /// A branch has a separate history and cannot use this window.
    Unsupported,
    Missing,
    Read(Error),
    Plan(reduction::Error),
    /// Minimum required positions, including the prefix if collapsed.
    Full(u128),
    /// Unexpected planner output.
    Invalid,
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "review: {self:?}")
    }
}
impl std::error::Error for Stop {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::Plan(error) => Some(error),
            _ => None,
        }
    }
}

/// One authorization, operator and destination. Instances never share candidates.
pub struct Reader {
    root: PathBuf,
    binding: Binding,
    handle: Arc<()>,
    active: bool,
    coordinator: Coordinator,
}

/// The first `records` entries represent `turns` complete turns.
/// A nonempty prefix costs one position. Zero counts mean no fold.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Fold {
    pub records: usize,
    pub turns: usize,
}

/// Opaque until confirmed by its reader. Drop to release the private snapshot.
pub struct Candidate {
    handle: Arc<()>,
    source: SessionSnapshot,
    cancel: Cancellation,
    fold: Fold,
}

/// Historical data at the second read. Grants no authority to act or replay.
pub struct Window {
    source: SessionSnapshot,
    fold: Fold,
}

impl Window {
    pub fn fold(&self) -> Fold {
        self.fold
    }

    /// All original entries, including the collapsed prefix.
    pub fn original(&self) -> Result<&[Entry], Stop> {
        self.source.since(0).map_err(Stop::Read)
    }

    /// The intact suffix after the fold, with original sequence numbers.
    pub fn visible(&self) -> Result<&[Entry], Stop> {
        self.source
            .since(self.fold.records as u64)
            .map_err(Stop::Read)
    }
}

impl Reader {
    /// The host supplies a verified stable absolute path to its own private
    /// directory and the complete binding. Construction performs no I/O.
    pub fn new(root: impl Into<PathBuf>, binding: Binding) -> Self {
        Self {
            root: root.into(),
            binding,
            handle: Arc::new(()),
            active: true,
            coordinator: Coordinator::default(),
        }
    }

    /// Permanently invalidate pending candidates. Delivered data is unaffected.
    pub fn revoke(&mut self) {
        self.active = false;
    }

    fn read(&self, cancel: &Cancellation) -> Result<SessionSnapshot, Stop> {
        if !self.active {
            return Err(Stop::Access);
        }
        if cancel.is_cancelled() {
            return Err(Stop::Aborted);
        }
        let source = Session::inspect(&self.root, &self.binding)
            .map_err(Stop::Read)?
            .ok_or(Stop::Missing)?;
        if !source.ancestry().is_empty() {
            return Err(Stop::Unsupported);
        }
        Ok(source)
    }

    /// Budget one position per visible entry and one per nonempty fold.
    /// Recompute from the log on every call. Cancellation is cooperative.
    pub async fn prepare(&self, target: u64, cancel: &Cancellation) -> Result<Candidate, Stop> {
        let source = self.read(cancel)?;
        let fold = plan::choose(
            source.since(0).map_err(Stop::Read)?,
            target,
            &self.coordinator,
            cancel,
        )
        .await?;
        Ok(Candidate {
            handle: self.handle.clone(),
            source,
            cancel: cancel.clone(),
            fold,
        })
    }

    /// Recheck the host's authorization before calling. This operation validates
    /// reader identity, binding and every entry, without taking the writer lock.
    pub fn confirm(&self, candidate: Candidate) -> Result<Window, Stop> {
        if !Arc::ptr_eq(&self.handle, &candidate.handle) {
            return Err(Stop::Access);
        }
        let latest = self.read(&candidate.cancel)?;
        candidate.finish(latest)
    }
}

impl Candidate {
    fn finish(self, latest: SessionSnapshot) -> Result<Window, Stop> {
        if latest.since(0).map_err(Stop::Read)? != self.source.since(0).map_err(Stop::Read)? {
            return Err(Stop::Changed);
        }
        if self.cancel.is_cancelled() {
            return Err(Stop::Aborted);
        }
        Ok(Window {
            source: latest,
            fold: self.fold,
        })
    }
}
