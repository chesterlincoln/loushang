//! Single-owner coordination for workers in one small, trusted agent tree.
//!
//! The scheduler authorizes requests, bounds inputs and retries, and retains
//! this controller until all children are released. Dropping it cannot wait
//! for a task, transfer its resources, or confirm that cleanup succeeded.

use super::registry::{AgentRef, Error, Registration, Registry};
use std::cmp::Reverse;

#[derive(Debug, PartialEq, Eq)]
pub enum Progress {
    Pending,
    Done,
}

/// A trusted, initially dormant task adapter. Calls and destruction must be
/// quick, nonblocking and panic-free. Retain progress across retries, including
/// failures with unknown outcomes. Never repeat a completed side effect.
pub trait Worker {
    type Input;
    type Error;

    /// Success means acceptance only. Reconcile an error before resending.
    fn deliver(&mut self, input: Self::Input) -> Result<(), Self::Error>;
    /// Request a stop once. Return Done only after the owned task has exited.
    fn try_stop(&mut self) -> Result<Progress, Self::Error>;
    /// Return Done only after releasing resources and handing off evidence.
    fn try_dispose(&mut self) -> Result<Progress, Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Access<E> {
    Registry(Error),
    Root,
    Closing,
    Worker(E),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Phase {
    Stop,
    Dispose,
}

/// A report about one actual member, which may be deeper than the target.
#[must_use = "record the actual member and phase before scheduling another attempt"]
#[derive(Debug, PartialEq, Eq)]
pub enum Close<E> {
    /// No matching child here. This does not prove prior cleanup.
    Absent,
    Root,
    Waiting(AgentRef, Phase),
    Failed(AgentRef, Phase, E),
    Released(AgentRef),
}

struct Slot<W> {
    ticket: Registration,
    worker: W,
    closing: Option<Phase>,
}

impl<W: Worker> Slot<W> {
    fn step(&mut self) -> Close<W::Error> {
        let id = self.ticket.agent();
        loop {
            let phase = self
                .closing
                .expect("the entire subtree is sealed before cleanup");
            let action = match phase {
                Phase::Stop => self.worker.try_stop(),
                Phase::Dispose => self.worker.try_dispose(),
            };
            match action {
                Ok(Progress::Pending) => return Close::Waiting(id, phase),
                Err(error) => return Close::Failed(id, phase, error),
                Ok(Progress::Done) if phase == Phase::Stop => self.closing = Some(Phase::Dispose),
                Ok(Progress::Done) => break,
            }
        }
        // Only this controller owns tickets. The deepest member has no
        // children, and no reservation can span a call to close_step.
        assert_eq!(self.ticket.confirm_closed(), Ok(true));
        Close::Released(id)
    }
}

/// Owns every registration together with its worker. One per root run.
#[must_use = "retain the controller until all workers have been released"]
pub struct Children<W> {
    registry: Registry,
    slots: Vec<Slot<W>>,
}

fn rank(id: &AgentRef) -> (Reverse<usize>, &str) {
    (Reverse(id.path().matches('/').count()), id.path())
}

impl<W: Worker> Children<W> {
    /// Capacity includes the root. Root depth is zero.
    pub fn new(capacity: usize, depth: usize) -> Result<Self, Error> {
        Ok(Self {
            registry: Registry::new(capacity, depth)?,
            slots: Vec::new(),
        })
    }

    pub fn root(&self) -> AgentRef {
        self.registry.root()
    }

    fn index(&self, id: &AgentRef) -> Option<usize> {
        self.slots.iter().position(|s| s.ticket.agent() == *id)
    }

    /// Reserve before constructing. The synchronous factory must roll back
    /// temporary resources on error. Keep the returned identity before delivery.
    pub fn attach(
        &mut self,
        parent: &AgentRef,
        name: &str,
        make: impl FnOnce() -> Result<W, W::Error>,
    ) -> Result<AgentRef, Access<W::Error>> {
        if self
            .index(parent)
            .is_some_and(|i| self.slots[i].closing.is_some())
        {
            return Err(Access::Closing);
        }
        let reservation = self
            .registry
            .reserve(parent, name)
            .map_err(Access::Registry)?;
        let worker = make().map_err(Access::Worker)?;
        let ticket = reservation.commit();
        let id = ticket.agent();
        self.slots.push(Slot {
            ticket,
            worker,
            closing: None,
        });
        Ok(id)
    }

    /// Deliver to the original attachment only. Failure retains the worker.
    pub fn deliver(&mut self, target: &AgentRef, input: W::Input) -> Result<(), Access<W::Error>> {
        if *target == self.root() {
            return Err(Access::Root);
        }
        let i = self.index(target).ok_or(Access::Registry(Error::Stale))?;
        let slot = &mut self.slots[i];
        if slot.closing.is_some() {
            return Err(Access::Closing);
        }
        slot.worker.deliver(input).map_err(Access::Worker)
    }

    /// Snapshot in cleanup order. Consult retry state before acting on it.
    pub fn closing(&self) -> Vec<AgentRef> {
        let mut ids: Vec<_> = self
            .slots
            .iter()
            .filter(|s| s.closing.is_some())
            .map(|s| s.ticket.agent())
            .collect();
        ids.sort_unstable_by(|a, b| rank(a).cmp(&rank(b)));
        ids
    }

    /// Seal the target and all descendants against delivery and attachment.
    /// Advance only the deepest member, breaking ties by ascending path.
    /// Defer overlapping requests while that member is awaiting verification.
    pub fn close_step(&mut self, target: &AgentRef) -> Close<W::Error> {
        if *target == self.root() {
            return Close::Root;
        }
        let Some(mut next) = self.index(target) else {
            return Close::Absent;
        };
        // The registry is private. Every published child has one slot and
        // remains registered until that slot completes its disposal step.
        let descendants = self
            .registry
            .descendants(target)
            .expect("a current slot is registered");
        self.slots[next].closing.get_or_insert(Phase::Stop);
        let mut first = target.clone();
        for id in descendants {
            let i = self.index(&id).expect("each registered child has a worker");
            self.slots[i].closing.get_or_insert(Phase::Stop);
            if rank(&id) < rank(&first) {
                first = id;
                next = i;
            }
        }
        let report = self.slots[next].step();
        if matches!(report, Close::Released(_)) {
            self.slots.swap_remove(next);
        }
        report
    }
}
