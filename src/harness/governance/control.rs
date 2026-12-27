//! One trusted host, one verified root and one local execution lane.
//! The host authenticates subjects and owns the actual execution and recovery ports.
//! No ticket is a portable credential or an approval.
use super::approval::Right;
use crate::{agent::Failure, ai::Cancellation};
use std::sync::{Arc, Mutex, MutexGuard};

/// Rights for this lane's fixed action and target. Widening requires a new ticket.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    RefuseOnly,
    Review,
    Execute,
}

impl Scope {
    /// Evaluate one review step. Never cache this decision across callbacks.
    pub fn permits(self, right: Right) -> bool {
        match right {
            Right::Preview | Right::Refuse => true,
            Right::Read => self != Self::RefuseOnly,
            Right::Approve => self == Self::Execute,
        }
    }
}

/// An opaque generation. Clones expire together, including on same-subject takeover.
#[derive(Clone)]
pub struct Ticket(Arc<u64>);

struct Duty {
    ticket: Ticket,
    dispatched: bool,
}

#[derive(Default)]
struct Book {
    current: Option<(Ticket, Scope)>,
    duty: Option<Duty>,
    closed: bool,
}

impl Book {
    fn scope(&self, ticket: &Ticket) -> Result<Scope, Failure> {
        let (current, scope) = self.current.as_ref().ok_or(Failure::Policy)?;
        Arc::ptr_eq(&ticket.0, &current.0)
            .then_some(*scope)
            .ok_or(Failure::Policy)
    }

    fn access(&self, subject: u64, ticket: &Ticket) -> Result<Scope, Failure> {
        if *ticket.0 != subject {
            return Err(Failure::Policy);
        }
        self.scope(ticket)
    }

    fn issue(&mut self, subject: u64, scope: Scope) -> Ticket {
        let ticket = Ticket(Arc::new(subject));
        self.current = Some((ticket.clone(), scope));
        ticket
    }

    fn active(&self) -> Result<Scope, Failure> {
        self.scope(&self.duty.as_ref().ok_or(Failure::Policy)?.ticket)
    }
}

struct Lane {
    verify_root: Box<dyn Fn() -> bool + Send + Sync>,
    book: Mutex<Book>,
}

impl Lane {
    fn lock(&self) -> Result<MutexGuard<'_, Book>, Failure> {
        self.book.lock().map_err(|_| Failure::Policy)
    }

    fn checked(&self) -> Result<MutexGuard<'_, Book>, Failure> {
        let book = self.lock()?;
        if book.closed || !(self.verify_root)() {
            return Err(Failure::Policy);
        }
        Ok(book)
    }
}

/// Held only by the trusted issuer. Dropping it closes admission permanently.
pub struct Controller(Arc<Lane>);

/// Keep this unique port with the original executor until reconciliation finishes.
pub struct ExecutionGate {
    lane: Arc<Lane>,
    next: u64,
}

/// Bind once per live root. Supply stable host-authenticated subject IDs throughout.
/// The verifier must check that same registration, be bounded and never reenter
/// this lane. It runs under the same lock as local delivery and revocation.
pub fn bind(verify_root: impl Fn() -> bool + Send + Sync + 'static) -> (Controller, ExecutionGate) {
    let lane = Arc::new(Lane {
        verify_root: Box::new(verify_root),
        book: Mutex::default(),
    });
    (Controller(lane.clone()), ExecutionGate { lane, next: 1 })
}

impl Controller {
    /// Issue only if no generation is live.
    pub fn grant(&mut self, subject: u64, scope: Scope) -> Result<Ticket, Failure> {
        let mut book = self.0.checked()?;
        if book.current.is_some() {
            return Err(Failure::Policy);
        }
        Ok(book.issue(subject, scope))
    }

    /// Replace exactly this generation without transferring any pending duty.
    pub fn takeover(
        &mut self,
        previous: &Ticket,
        subject: u64,
        scope: Scope,
    ) -> Result<Ticket, Failure> {
        let mut book = self.0.checked()?;
        book.scope(previous)?;
        Ok(book.issue(subject, scope))
    }

    pub fn query(&self, subject: u64, ticket: &Ticket) -> Result<Scope, Failure> {
        self.0.checked()?.access(subject, ticket)
    }

    /// Keep refusal available while withdrawing both read and execution rights.
    pub fn withdraw_read(&mut self, ticket: &Ticket) -> Result<(), Failure> {
        let mut book = self.0.checked()?;
        book.scope(ticket)?;
        book.current = Some((ticket.clone(), Scope::RefuseOnly));
        Ok(())
    }

    /// A late or repeated revocation cannot remove the successor.
    pub fn revoke(&mut self, ticket: &Ticket) -> Result<bool, Failure> {
        let mut book = self.0.lock()?;
        if book.scope(ticket).is_err() {
            return Ok(false);
        }
        book.current = None;
        Ok(true)
    }

    /// False on uncertainty. This says nothing about success or release of a root.
    pub fn idle(&self) -> bool {
        self.0.lock().is_ok_and(|book| book.duty.is_none())
    }

    /// Fence all future access. The executor can still settle its existing duty.
    pub fn close(&mut self) {
        if let Ok(mut book) = self.0.lock() {
            book.closed = true;
            book.current = None;
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.close()
    }
}

impl ExecutionGate {
    /// Reserve the next operation before asking for approval. Accepted numbers
    /// start at one and are spent even if refused, cancelled or taken over.
    pub fn begin(
        &mut self,
        subject: u64,
        ticket: &Ticket,
        seq: u64,
        cancel: &Cancellation,
    ) -> Result<(), Failure> {
        let mut book = self.lane.checked()?;
        book.access(subject, ticket)?;
        if book.duty.is_some() {
            return Err(Failure::Unresolved);
        }
        if self.next != seq {
            return Err(Failure::Duplicate);
        }
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        self.next = seq.checked_add(1).ok_or(Failure::Policy)?;
        book.duty = Some(Duty {
            ticket: ticket.clone(),
            dispatched: false,
        });
        Ok(())
    }

    /// Recheck the original operation's generation, including after delivery.
    pub fn scope(&self) -> Result<Scope, Failure> {
        self.lane.checked()?.active()
    }

    /// Commit at most one bounded synchronous local delivery after R32 approval.
    /// The trusted closure must never wait, reenter the lane or run plugin code.
    /// Even a failed attempt consumes the slot. Reconcile before another operation.
    pub fn dispatch(
        &self,
        cancel: &Cancellation,
        deliver: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<(), Failure> {
        let mut book = self.lane.checked()?;
        if book.active()? != Scope::Execute {
            return Err(Failure::Policy);
        }
        let duty = book.duty.as_mut().ok_or(Failure::Policy)?;
        if duty.dispatched {
            return Err(Failure::Duplicate);
        }
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        duty.dispatched = true;
        deliver()
    }

    /// Pending duties remain visible after close or loss of the root.
    pub fn pending(&self) -> Result<bool, Failure> {
        Ok(self.lane.lock()?.duty.is_some())
    }

    /// Release admission only after the owner has settled and cleaned up.
    /// This does not write a result or replace Session reconciliation.
    pub fn finish(&mut self) -> Result<(), Failure> {
        self.lane.lock()?.duty = None;
        Ok(())
    }
}
