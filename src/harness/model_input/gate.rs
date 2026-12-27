//! Commit private inputs before each AI transport attempt.
//!
//! Use one [Gate] per Run::start_recorded. A trusted host keeps the original
//! session, permission and composition stable until the run and [Gate::retire]
//! have settled. Never delegate the recorder or access to this state to a
//! plugin, adapter or client. The host must separately account for delivery.
//! Decorators must forward [Recorder::finished_with_transport] to the same
//! recorder, even during cancellation. Forwarding only the old notification
//! leaves the report missing.
//!
//! Call [Worker::run] on a dedicated, bounded host thread. Create a [Source]
//! and [Permission] together, keep the latter with the supervisor, and pass
//! a single [Lease] to [Gate::new]. See the preparation_gate example.
mod admission;
mod closure;
mod notification;
#[cfg(test)]
mod tests;
mod worker;
pub use admission::{Assembly, Evidence, Lease, Mount, Permission, Purpose, Site, Source};
pub use notification::{CallReport, Observation};
pub use worker::Worker;

use super::{
    Error, Projection,
    archive::Checkpoint,
    journal::{self, Journal},
};
use crate::{
    agent::Failure,
    ai::{self, CallError, Recorder},
    harness::governance::{Recording, Sampling},
};
use closure::{Phase, Reports};
use std::sync::{Arc, Weak};
use tokio::sync::{Mutex, OwnedMutexGuard};

/// Safe refusal category. Never include input or authorization details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    Policy,
    Storage,
}

/// Local recording diagnostics, independent of the AI outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fault {
    Bind(Refusal),
    Invalid,
    Capture(Error),
    Intent(Refusal),
    Journal(journal::Error),
    Confirm(Refusal),
    /// No decision was handed back. Writes might have completed.
    Interrupted,
}

/// Independent host authority. Do not reenter the gate or expose raw inputs.
pub trait Authority: Send + 'static {
    /// Return the same original source, independent of any request or lease.
    fn source(&self) -> &Source;

    /// Read the host's trusted session facts in memory. Reject missing or stale
    /// facts. Do not infer purpose from the round or profile from the mount.
    fn observe(&self, sample: &Sampling<'_>) -> Result<Evidence, Refusal>;

    /// Check the session, position, policy and full model in memory. Retain the
    /// sample and facts by site for independent rechecks in intent and confirm.
    fn bind(&mut self, sample: Sampling<'_>, facts: Evidence) -> Result<Site, Refusal>;

    /// Register the terminal reader after a successful bind, before preparation.
    ///
    /// The default discards it. To opt in, keep it beside the original sample
    /// using its unique [Site]. Use bounded in-memory work only. Never block,
    /// reenter the gate or lend the report to another task. Reject duplicate
    /// sites, a lost binding or insufficient capacity before returning success.
    /// A refusal ends admission with [Fault::Bind] and stops future bindings.
    /// It cannot undo an earlier bind. A successful registration need not
    /// receive a notification. See [CallReport::read] and [Gate::retire].
    fn track(&mut self, _report: CallReport) -> Result<(), Refusal> {
        Ok(())
    }

    /// Recheck authority and durably remember the original intent before append.
    /// Runs on a blocking worker, possibly after the AI waiter has gone away.
    fn intent(&mut self, site: Site, before: Checkpoint, input: &Projection)
    -> Result<(), Refusal>;

    /// Store the receipt independently and recheck permission. A refusal cannot
    /// roll back the committed input. This callback must never send anything.
    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal>;
}

/// Returned once all in-flight preparation work has exited. Reconcile intents
/// even when the journal itself is not fenced. Check [Journal::closure_error]
/// separately from admission and preparation failures. No authority is renewed.
pub struct Retired<A> {
    pub journal: Journal,
    pub authority: A,
    pub failure: Option<Fault>,
}

struct State<A> {
    worker: Worker,
    lease: Lease,
    owner: Retired<A>,
    reports: Reports,
    last: Option<(String, u16)>,
}
type Slot<A> = Option<State<A>>;

/// A single task's policy and writer. Needs a Tokio runtime with a blocking
/// pool. Dropping this value cannot wait for work or retrieve diagnostics.
pub struct Gate<A> {
    phase: Phase,
    slot: Arc<Mutex<Slot<A>>>,
}

impl<A: Authority> Gate<A> {
    /// Keep the lease until handoff. Check its domain at every sampling
    /// boundary before consulting the independent host facts.
    /// A [Journal::create_tracked] writer retains its own terminal reader.
    /// Such a gate accepts at most 4096 distinct bindings including unused
    /// ones, and rejects sites already prepared by this source before track.
    pub fn new(worker: &Worker, lease: Lease, journal: Journal, authority: A) -> Self {
        let failure = journal
            .fenced()
            .then_some(Fault::Journal(journal::Error::Fenced));
        let phase = Phase::new(&journal);
        let owner = Retired {
            journal,
            authority,
            failure,
        };
        let state = State {
            worker: worker.clone(),
            lease,
            owner,
            reports: Reports::default(),
            last: None,
        };
        Self {
            phase,
            slot: Arc::new(Mutex::new(Some(state))),
        }
    }
}

impl<A: Authority> Recording for Gate<A> {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        let active = self.phase.active().ok_or(Failure::Storage)?;
        let mut slot = self.slot.try_lock().map_err(|_| Failure::Storage)?;
        let state = slot.as_mut().ok_or(Failure::Storage)?;
        if state.owner.failure.is_some() {
            return Err(Failure::Storage);
        }
        // A callback that unwinds must not leave a usable old binding.
        state.owner.failure = Some(Fault::Interrupted);
        let model = site.model.clone();
        let (key, notify) = state.authorize(site).map_err(|error| {
            state.owner.failure = Some(Fault::Bind(error));
            match error {
                Refusal::Policy => Failure::Policy,
                Refusal::Storage => Failure::Storage,
            }
        })?;
        *active = Arc::new(());
        state.last = None;
        state.owner.failure = None;
        Ok(Arc::new(Attempt {
            slot: Arc::downgrade(&self.slot),
            token: Arc::downgrade(active),
            model,
            site: key,
            notify,
        }))
    }
}

// Only the host and an accepted in-flight operation own the state. Distinct
// tokens reject delayed callbacks even if the host reused a sampling key.
struct Attempt<A> {
    slot: Weak<Mutex<Slot<A>>>,
    token: Weak<()>,
    notify: notification::Sender,
    model: ai::Model,
    site: Site,
}
impl<A> Attempt<A> {
    fn claim(&self) -> Result<OwnedMutexGuard<Slot<A>>, CallError> {
        let mut guard = self
            .slot
            .upgrade()
            .ok_or(CallError::Recording)?
            .try_lock_owned()
            .map_err(|_| CallError::Recording)?;
        let state = guard.as_mut().ok_or(CallError::Recording)?;
        // Check after locking. Binding a replacement and retiring the gate
        // both drop the original token, even when the retire waiter is lost.
        if state.owner.failure.is_some() || self.token.upgrade().is_none() {
            return Err(CallError::Recording);
        }
        state.owner.failure = Some(Fault::Invalid);
        Ok(guard)
    }

    fn capture(
        &self,
        state: &mut State<A>,
        input: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<Projection, CallError> {
        let ordered = match &state.last {
            None => p.attempt == 1,
            Some((id, n)) => id == p.call_id && n.checked_add(1) == Some(p.attempt),
        };
        if input.model != &self.model || !ordered {
            return Err(CallError::Recording);
        }
        state.owner.failure = Some(Fault::Interrupted);
        Projection::capture(input, p).map_err(|error| {
            state.owner.failure = Some(Fault::Capture(error));
            CallError::Recording
        })
    }
}

impl<A: Authority> State<A> {
    fn verified_facts(&self, sample: &Sampling<'_>) -> Result<Evidence, Refusal> {
        let authority = &self.owner.authority;
        let source = authority.source();
        source.verify_lease(&self.lease)?;
        let facts = authority.observe(sample)?;
        source.verify_facts(sample.round, &facts)?;
        Ok(facts)
    }

    fn authorize(&mut self, sample: Sampling<'_>) -> Result<(Site, notification::Sender), Refusal> {
        self.worker.current().ok_or(Refusal::Policy)?;
        self.reports.check_capacity()?;
        let facts = self.verified_facts(&sample)?;
        let authority = &mut self.owner.authority;
        let journal = &self.owner.journal;
        let start = journal.confirmed();
        let site = authority.bind(sample, facts)?;
        let (notify, report) = notification::pair(site);
        if journal.revision().is_some() {
            self.reports.register(journal, start, &report)?;
        }
        authority.track(report)?;
        Ok((site, notify))
    }

    fn commit(&mut self, key: Site, snapshot: Projection) -> Result<(), Fault> {
        let Retired {
            authority, journal, ..
        } = &mut self.owner;
        self.reports
            .before_intent(journal)
            .map_err(Fault::Journal)?;
        authority
            .intent(key, journal.confirmed(), &snapshot)
            .map_err(Fault::Intent)?;
        let at = journal
            .append_input(key.id(), &snapshot)
            .map_err(Fault::Journal)?;
        authority
            .confirm(key, at, &snapshot)
            .map_err(Fault::Confirm)?;
        self.last = Some((snapshot.call_id().to_owned(), snapshot.attempt()));
        Ok(())
    }
}

#[async_trait::async_trait]
impl<A: Authority> Recorder for Attempt<A> {
    fn finished_with_transport(&self, outcome: ai::Outcome<'_>, attempts: &[ai::Transport]) {
        self.notify.finish(outcome, attempts);
    }

    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        // Even a valid ticket cannot commit without the logical input.
        drop(self.claim()?);
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        let mut guard = self.claim()?;
        let state = guard.as_mut().ok_or(CallError::Recording)?;
        // Freeze borrowed values on the dedicated workflow thread. Do not
        // clone unchecked input into the blocking pool.
        let pool = state.worker.current().ok_or(CallError::Recording)?;
        let snapshot = self.capture(state, input, p)?;
        let site = self.site;
        // Keep the guard through the handoff. The blocking worker cannot
        // clear Interrupted: only the future receiving the result can do so.
        // If that future disappears, retire still waits for guard release.
        let mut job = worker::dispatch(pool, guard, move |mut guard| {
            let result = guard
                .as_mut()
                .ok_or(Fault::Interrupted)
                .and_then(|s| s.commit(site, snapshot));
            (guard, result)
        })
        .ok_or(CallError::Recording)?;
        let (mut guard, decision) = worker::receive(&mut job)
            .await
            .ok_or(CallError::Recording)?;
        let state = guard.as_mut().ok_or(CallError::Recording)?;
        state.owner.failure = decision.err();
        decision.map_err(|_| CallError::Recording)
    }
}
