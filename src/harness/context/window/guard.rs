//! Per-attempt capacity checks for an already authorized recorder.
use super::{Balance, CapacityError, Count, Room, Window};
use crate::ai::{CallError, Outcome, Prepared, Recorder, Request, Transport};
use std::sync::Arc;

/// Trusted synchronous policy for authorized logical inputs and provider bodies.
/// Run on a bounded worker. Do not persist or transmit the borrowed inputs.
/// These hooks cannot preempt a slow policy and must not block on I/O.
pub trait Capacity: Send + Sync + 'static {
    /// Select the applicable window for this attempt. A refusal ends the check.
    fn select(&self, logical: &Request<'_>, prepared: &Prepared<'_>) -> Result<Window, CallError>;
    /// Count the full logical input. Return Unknown if the required accuracy is unavailable.
    fn count(&self, logical: &Request<'_>) -> Count;
    /// Observe the result even on a short or unknown input. Can veto, never grant.
    fn checked(
        &self,
        prepared: &Prepared<'_>,
        assessment: Result<&Room, CapacityError>,
    ) -> Result<(), CallError>;
}

/// Apply capacity checks before the existing authorization and recording step.
/// Install after binding each sample or on the turn, never both. The original
/// recorder must recheck authority and policy before allowing a send. It may
/// receive a final observation even when no attempt reached it.
pub fn guard(next: Arc<dyn Recorder>, policy: impl Capacity) -> Arc<dyn Recorder> {
    Arc::new(Checked { next, policy })
}

struct Checked<P> {
    next: Arc<dyn Recorder>,
    policy: P,
}

impl<P: Capacity> Checked<P> {
    fn check(&self, logical: &Request<'_>, prepared: &Prepared<'_>) -> Result<(), CallError> {
        let selected = self.policy.select(logical, prepared)?;
        let result = selected.assess(logical, |request| self.policy.count(request));
        self.policy
            .checked(prepared, result.as_ref().map_err(|e| *e))?;
        let room = result.map_err(|_| CallError::Recording)?;
        match room.balance {
            Balance::Available(_) => Ok(()),
            Balance::Short(_) => Err(CallError::Recording),
        }
    }
}

#[async_trait::async_trait]
impl<P: Capacity> Recorder for Checked<P> {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        // Prepared alone cannot establish the logical input.
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        logical: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        self.check(&logical, &prepared)
            .map_err(|_| CallError::Recording)?;
        self.next.record_attempt(logical, prepared).await
    }

    fn finished(&self, outcome: Outcome<'_>) {
        self.next.finished(outcome)
    }

    fn finished_with_transport(&self, outcome: Outcome<'_>, attempts: &[Transport]) {
        self.next.finished_with_transport(outcome, attempts)
    }
}
