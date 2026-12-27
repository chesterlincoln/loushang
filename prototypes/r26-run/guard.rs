//! 独立消费原型。仅用于已授权的完整逻辑请求与准备体。
use loushang::{
    ai::{CallError, Outcome, Prepared, Recorder, Request, Transport},
    harness::context::window::{Balance, CapacityError, Count, Room, Window},
};
use std::sync::Arc;

/// 本机同步策略，只在授权范围内计量，不记录原文。
pub trait Capacity: Send + Sync + 'static {
    fn select(&self, logical: &Request<'_>, prepared: &Prepared<'_>) -> Result<Window, CallError>;
    fn count(&self, logical: &Request<'_>) -> Count;
    fn checked(
        &self,
        prepared: &Prepared<'_>,
        assessment: Result<&Room, CapacityError>,
    ) -> Result<(), CallError>;
}

pub fn guard(next: Arc<dyn Recorder>, policy: impl Capacity) -> Arc<dyn Recorder> {
    Arc::new(Checked { next, policy })
}

struct Checked<P> {
    next: Arc<dyn Recorder>,
    policy: P,
}

#[async_trait::async_trait]
impl<P: Capacity> Recorder for Checked<P> {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        logical: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        let selected = self
            .policy
            .select(&logical, &prepared)
            .map_err(|_| CallError::Recording)?;
        let result = selected.assess(&logical, |request| self.policy.count(request));
        self.policy
            .checked(&prepared, result.as_ref().map_err(|e| *e))
            .map_err(|_| CallError::Recording)?;
        match result {
            Ok(Room {
                balance: Balance::Available(_),
                ..
            }) => self.next.record_attempt(logical, prepared).await,
            _ => Err(CallError::Recording),
        }
    }
    fn finished(&self, outcome: Outcome<'_>) {
        self.next.finished(outcome)
    }
    fn finished_with_transport(&self, outcome: Outcome<'_>, attempts: &[Transport]) {
        self.next.finished_with_transport(outcome, attempts)
    }
}
