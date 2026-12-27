//! The executor can keep its duty to report even after the writer closes.
use super::{Action, Disposition, Error, Receipt, Session, State, storage};

/// Responsibility for reporting one already approved operation. No launch authority.
/// Only a trusted executor may hold this value. Losing it leaves the outcome unknown.
pub struct Execution {
    origin: storage::Origin,
    prefix: String,
    decision: usize,
    call: String,
}

/// A non-serializable outcome from the original executor. Keep it until acknowledged.
pub struct Confirmation {
    execution: Execution,
    outcome: Disposition,
}

impl Execution {
    /// Approval sequence within this session. Not a global operation identity.
    pub fn decision(&self) -> u64 {
        self.decision as u64
    }

    /// The full stored call key. Compare only within the original job and source.
    pub fn call(&self) -> &str {
        &self.call
    }

    /// Call only after verified non-start or termination, and in either case after
    /// all prepared and execution resources have been cleaned up.
    /// A cancellation request, disconnection or timeout alone is insufficient.
    pub fn confirm(self, outcome: Disposition) -> Confirmation {
        Confirmation {
            execution: self,
            outcome,
        }
    }
}

impl Session {
    /// Take the reporting handle once, before starting a newly approved operation.
    /// Reopened sessions always recover first and cannot recreate this handle.
    pub fn take_execution(&mut self) -> Result<Execution, Error> {
        self.verify_owner()?;
        let State::Executing(call) = &self.state else {
            return Err(Error::State);
        };
        if self.claimed {
            return Err(Error::State);
        }
        let disk = self.disk.as_ref().ok_or(Error::State)?;
        let origin = disk.origin().inspect_err(|_| self.poisoned = true)?;
        let prefix = storage::checksum(&self.binding, &self.log)?;
        self.claimed = true;
        Ok(Execution {
            origin,
            prefix,
            decision: self.log.len(),
            call: call.clone(),
        })
    }

    /// Close an interrupted batch without executing anything. Retry with the same
    /// operation ID and confirmation after a lost acknowledgement, reopening on I/O error.
    pub fn reconcile(&mut self, op: &str, proof: &Confirmation) -> Result<Receipt, Error> {
        self.verify_owner()?;
        let execution = &proof.execution;
        self.disk
            .as_ref()
            .ok_or(Error::State)?
            .matches_origin(&execution.origin)?;
        let prefix = self.log.get(..execution.decision).ok_or(Error::Stale)?;
        if storage::checksum(&self.binding, prefix)? != execution.prefix {
            return Err(Error::Stale);
        }
        self.append(
            op,
            Action::Settled {
                decision: execution.decision(),
                call: execution.call.clone(),
                outcome: proof.outcome,
            },
        )
    }
}
