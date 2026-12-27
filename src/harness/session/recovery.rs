//! One outstanding tool at a time. The executor outlives the session writer.
use super::{Error, Execution, Session, State};
use std::sync::{Arc, Mutex, Weak};

type Slot = Mutex<Option<Execution>>;
pub(super) type Registration = Weak<Slot>;

/// The original executor's exclusive inbox for a governed operation.
/// Keep outside the service, together with the independent execution record.
/// Do not give it to clients or plugins. Losing it can leave a batch unresolved.
#[must_use = "retain this handle until the writer is gone and the executor has accounted for the job"]
pub struct ExecutionRecovery(Arc<Slot>);

impl ExecutionRecovery {
    /// Returns Busy while the original session exists, including after cancellation.
    /// Once released, take at most one outstanding reporting obligation.
    /// Neither absence nor presence proves whether the effect took place.
    /// Reauthorize and check the original history before using an execution record.
    pub fn take(&mut self) -> Result<Option<Execution>, Error> {
        // The registration is the only Weak. Its lifetime covers the writer lock.
        // Exclusive access rules out both that registration and in-flight deposits.
        let slot = Arc::get_mut(&mut self.0).ok_or(Error::Busy)?;
        Ok(slot.get_mut().map_err(|_| Error::State)?.take())
    }
}

impl Session {
    /// Register once while idle, before moving this writer to a governed run.
    /// Only the trusted original executor may collect. Manual approvals continue
    /// to use [Session::take_execution]. A reopened writer cannot recover old handles.
    pub fn execution_recovery(&mut self) -> Result<ExecutionRecovery, Error> {
        self.verify_owner()?;
        if self.disk.is_none() || self.state != State::Idle || self.recovery.is_some() {
            return Err(Error::State);
        }
        let slot = Arc::new(Mutex::new(None));
        self.recovery = Some(Arc::downgrade(&slot));
        Ok(ExecutionRecovery(slot))
    }

    /// Only after a fresh approval, before publishing it or handing off the job.
    pub(in crate::harness) fn retain_execution(&mut self) -> Result<(), Error> {
        if self.recovery.is_none() {
            return Ok(());
        }
        // Consume the unique reporting right even if its recipient has gone away.
        let execution = self.take_execution()?;
        let slot = self
            .recovery
            .as_ref()
            .and_then(Weak::upgrade)
            .ok_or(Error::State)?;
        let mut pending = slot.lock().map_err(|_| Error::State)?;
        if pending.is_some() {
            return Err(Error::State);
        }
        *pending = Some(execution);
        Ok(())
    }

    /// Only after storage acknowledged Result. A lost acknowledgement must
    /// leave the original intact until the executor can check durable history.
    pub(in crate::harness) fn release_execution(&self) -> Result<(), Error> {
        if let Some(slot) = self.recovery.as_ref().and_then(Weak::upgrade) {
            let completed = slot.lock().map_err(|_| Error::State)?.take();
            drop(completed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
