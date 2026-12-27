//! Check local branch references before retiring one idle session.
//!
//! Trusted hosts must serialize writes, authority changes and external references.
//! Protect the original source, operation, binding, selection and checkpoint in
//! independent storage. Never pass a client-supplied plan through as authority.
//! Recheck permissions before returning any result. See the cleanup example.
use super::{Checkpoint, Retirement, retirement_queue};
use crate::harness::{
    Binding, Error, SessionDirectory, SessionSummary,
    storage::{HeldLock, admission},
};
use std::fs::File;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The host could not clear a hold. None of these states permit removal.
pub enum Hold {
    Denied,
    InUse,
    Evidence,
    Unknown,
}

#[derive(Debug, PartialEq, Eq)]
/// Internal diagnostics. Do not disclose hidden branches or protected records.
pub enum Block {
    Held(Hold),
    Descendant,
    Storage(Error),
}

impl From<Error> for Block {
    fn from(error: Error) -> Self {
        Self::Storage(error)
    }
}

impl std::fmt::Display for Block {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "retention: {self:?}")
    }
}
impl std::error::Error for Block {}

/// The original intent, not an authorization or a unique source identity.
///
/// Each check receives the opened directory. Compare it against the registered
/// root. Recheck the original principal, lease, cancellation and all outstanding
/// obligations. Keep checks synchronous and non-reentrant. A failure is final
/// for this attempt. After the last check the storage step cannot be cancelled.
pub struct Removal {
    pub binding: Binding,
    pub revision: u64,
    pub operation: String,
    pub selection: [u8; 32],
}

impl Removal {
    /// Bind an operation to a reviewed version and the entire known queue.
    pub fn plan(
        item: &SessionSummary,
        operation: &str,
        queue: Option<&Checkpoint>,
    ) -> Result<Self, Block> {
        if !crate::harness::valid_id(operation) {
            return Err(Error::Invalid.into());
        }
        Ok(Self {
            binding: item.binding().clone(),
            revision: item.revision(),
            operation: operation.to_owned(),
            selection: item.retirement_key(queue),
        })
    }

    /// Read-only preflight. Drops all locks before returning.
    pub fn inspect(
        &self,
        source: &SessionDirectory,
        queue: Option<&Checkpoint>,
        check: impl Fn(&File) -> Result<(), Hold>,
    ) -> Result<(), Block> {
        let (_guard, current) = self.scan(source, &check)?;
        let item = self.select(&current, queue)?;
        let (disk, view) = current.prepare_resume(&item)?.acquire()?;
        retirement_queue(&disk, &view, queue)?;
        check(&source.root).map_err(Block::Held)
    }

    /// Recheck every local branch and replace only the approved history.
    /// On lost confirmation preserve the intent and reconcile with [Self::finish].
    pub fn retire(
        &self,
        source: &SessionDirectory,
        queue: Option<&Checkpoint>,
        check: impl Fn(&File) -> Result<(), Hold>,
    ) -> Result<Retirement, Block> {
        let (_guard, current) = self.scan(source, &check)?;
        let item = self.select(&current, queue)?;
        check(&source.root).map_err(Block::Held)?;
        Ok(current.retire(&item, &self.operation, queue)?)
    }

    /// Reconcile a release that was admitted by [Self::retire]. The host must
    /// rule out any reuse of the operation or reintroduction of the retired ID.
    /// This never starts a retirement or resumes a session writer.
    pub fn finish(
        &self,
        source: &SessionDirectory,
        check: impl Fn(&File) -> Result<(), Hold>,
    ) -> Result<Retirement, Block> {
        // 只收尾已退役的原事务。新分支不能再从退役目标派生。
        let _guard = reserve(source, &check)?;
        let status = source
            .retirement(&self.binding.session)?
            .ok_or(Error::Stale)?;
        if status.revision != self.revision
            || status.operation != self.operation
            || status.selection != self.selection
        {
            return Err(Error::Conflict.into());
        }
        check(&source.root).map_err(Block::Held)?;
        Ok(source.finish_retirement(&status)?)
    }

    fn select(
        &self,
        current: &SessionDirectory,
        queue: Option<&Checkpoint>,
    ) -> Result<SessionSummary, Block> {
        let item = current.summary(&self.binding.session)?;
        if item.binding() != &self.binding
            || item.revision() != self.revision
            || item.retirement_key(queue) != self.selection
        {
            return Err(Error::Stale.into());
        }
        Ok(item)
    }

    fn scan(
        &self,
        source: &SessionDirectory,
        check: &dyn Fn(&File) -> Result<(), Hold>,
    ) -> Result<(HeldLock, SessionDirectory), Block> {
        let guard = reserve(source, check)?;
        let current = SessionDirectory::scan_checked(&source.path, |file| {
            super::same_file(file, &source.root).is_ok()
        })?;
        reject_descendants(&current, &self.binding.session)?;
        Ok((guard, current))
    }
}

fn reserve(
    source: &SessionDirectory,
    check: &dyn Fn(&File) -> Result<(), Hold>,
) -> Result<HeldLock, Block> {
    check(&source.root).map_err(Block::Held)?;
    source.verify()?;
    Ok(admission::reserve(&source.root, 0, |_| Ok(()))?)
}

fn reject_descendants(source: &SessionDirectory, id: &str) -> Result<(), Block> {
    if source.ids().len() > SessionDirectory::MAX_CANDIDATES {
        return Err(Error::Capacity.into());
    }
    let mut left = SessionDirectory::LOG_BUDGET;
    for name in source.ids() {
        if let Some(entry) = source.observe(name, &mut left, false)?
            && entry.summary.lineage.iter().any(|step| step.id == id)
        {
            return Err(Block::Descendant);
        }
    }
    Ok(())
}
