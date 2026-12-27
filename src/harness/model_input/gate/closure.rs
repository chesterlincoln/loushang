//! The writer never has two calls with unsealed preparations. The next
//! sampling may bind, but cannot enter intent until its predecessor settles.
use super::{
    Authority, CallReport, Checkpoint, Gate, Journal, Observation, Refusal, Retired, journal,
    worker,
};
use std::{collections::BTreeSet, sync::Arc};
use tokio::task::JoinHandle;

type ResultOfClose = Result<(), journal::Error>;

struct Call {
    start: Checkpoint,
    report: CallReport,
}

#[derive(Default)]
pub(super) struct Reports {
    used: BTreeSet<[u8; 32]>,
    bound: Option<Call>,
    pending: Option<Call>,
    closing: bool,
    #[cfg(test)]
    pub(super) before_close: Option<Box<dyn FnOnce() + Send>>,
}

impl Reports {
    pub(super) fn check_capacity(&self) -> Result<(), Refusal> {
        if self.used.len() >= 4096 {
            return Err(Refusal::Policy);
        }
        Ok(())
    }

    pub(super) fn register(
        &mut self,
        journal: &Journal,
        start: Checkpoint,
        report: &CallReport,
    ) -> Result<(), Refusal> {
        let site = report.site().id();
        if journal.seen(site) || !self.used.insert(site) {
            return Err(Refusal::Policy);
        }
        // A superseded binding that never entered intent has no preparation.
        // Its identity stays reserved even after we drop the gate's reader.
        self.bound = Some(Call {
            start,
            report: report.retain(),
        });
        Ok(())
    }

    pub(super) fn before_intent(&mut self, journal: &mut Journal) -> ResultOfClose {
        if let Some(next) = self.bound.take() {
            self.close(journal)?;
            self.pending = Some(next);
        }
        Ok(())
    }

    fn needs_close(&self, journal: &Journal) -> bool {
        self.pending
            .as_ref()
            .is_some_and(|call| call.start != journal.confirmed())
    }

    fn close(&mut self, journal: &mut Journal) -> ResultOfClose {
        let Some(call) = self.pending.take() else {
            return Ok(());
        };
        // A panic here can also occur inside a later preparation whose
        // waiter has disappeared. Do not retry an uncertain closure.
        self.closing = true;
        #[cfg(test)]
        if let Some(hook) = self.before_close.take() {
            hook();
        }
        let notice = match call.report.read() {
            Observation::Reported { outcome, attempts } => Ok((outcome, attempts)),
            Observation::Missing => Err(journal::Error::MissingReport),
            Observation::Conflict => Err(journal::Error::Conflict),
        };
        let result = journal.close_call(call.report.site().id(), call.start, notice);
        self.closing = false;
        result
    }
}

pub(super) enum Phase {
    Legacy(Arc<()>),
    Open(Arc<()>),
    Waiting,
    Closing(JoinHandle<Option<ResultOfClose>>),
    Settled,
    Unresolved,
}

impl Phase {
    pub(super) fn new(journal: &Journal) -> Self {
        if journal.revision().is_some() {
            Self::Open(Arc::new(()))
        } else {
            Self::Legacy(Arc::new(()))
        }
    }

    async fn join(&mut self) {
        if let Self::Closing(job) = self {
            *self = match worker::receive(job).await {
                Some(Ok(())) => Self::Settled,
                _ => Self::Unresolved,
            };
        }
    }

    pub(super) fn active(&mut self) -> Option<&mut Arc<()>> {
        match self {
            Self::Legacy(token) | Self::Open(token) => Some(token),
            _ => None,
        }
    }
}

impl<A: Authority> Gate<A> {
    /// Wait after the run and recorder use have ended, on the original
    /// [super::Worker]. Cancelling this wait leaves ownership and any
    /// blocking task in the gate. Only one call can retrieve the result.
    /// Check [Journal::closure_error] even if the run succeeded.
    pub async fn retire(&mut self) -> Option<Retired<A>> {
        if matches!(self.phase, Phase::Legacy(_)) {
            return self.slot.lock().await.take().map(|state| state.owner);
        }
        if matches!(self.phase, Phase::Open(_)) {
            // Drop the binding before waiting for the in-flight writer.
            self.phase = Phase::Waiting;
        }
        if matches!(self.phase, Phase::Waiting) {
            self.phase = self.begin_close().await;
        }
        self.phase.join().await;
        let mut state = self.slot.lock().await.take()?;
        if matches!(self.phase, Phase::Unresolved) {
            state.owner.journal.unresolved();
        }
        Some(state.owner)
    }

    async fn begin_close(&self) -> Phase {
        let mut slot = self.slot.clone().lock_owned().await;
        let Some(state) = slot.as_mut() else {
            return Phase::Settled;
        };
        if state.reports.closing {
            return Phase::Unresolved;
        }
        if !state.reports.needs_close(&state.owner.journal) {
            return Phase::Settled;
        }
        let Some(pool) = state.worker.current() else {
            return Phase::Unresolved;
        };
        worker::dispatch(pool, slot, |mut slot| {
            let state = slot.as_mut().ok_or(journal::Error::Unconfirmed)?;
            state.reports.close(&mut state.owner.journal)
        })
        .map_or(Phase::Unresolved, Phase::Closing)
    }
}
