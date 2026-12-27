//! Compare an execution record and the original approval without changing either.
//! Only for the trusted host. Never infer launch, retry or settlement authority
//! from matching evidence. Do not expose orders or records to clients.

use super::{Action, Disposition, Entry, Error, HistoryCheckpoint, SessionSnapshot};

/// Retain at handoff, independently of the executor record. The source,
/// executor and job ID must remain unique within their original scope.
/// The plan must identify immutable targets, arguments and versions.
#[derive(Clone, PartialEq, Eq)]
pub struct Order {
    pub source: String,
    pub generation: u64,
    pub executor: String,
    pub id: String,
    pub plan: String,
    pub call: String,
    pub approval: HistoryCheckpoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// An independently verified step. Dispatch alone does not prove a start.
pub enum Fact {
    Reserved,
    Dispatched,
    Started,
    Finished(Disposition),
    Cleaned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// Last known fact, never a claim that a job is still running or safe to retry.
pub enum Status {
    Missing,
    Reserved,
    Dispatched,
    Started,
    AwaitingCleanup(Disposition),
    ConfirmedCleanup(Disposition),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
/// Only the session-side report for this approval.
pub enum SessionRecord {
    Approved,
    Interrupted { noted: bool },
    Online { failed: bool },
    Settled(Disposition),
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Observation {
    pub session: SessionRecord,
    pub executor: Status,
}

/// The original executor's authenticated, complete record through its current head.
pub struct Trail<'a> {
    pub order: &'a Order,
    pub facts: &'a [Fact],
}

/// Check one stable observation. Verify authorization, origin, freshness and
/// provenance separately. Supply None only for missing evidence, never for an
/// access or storage error. Online results require exactly success => !failed.
/// Recheck access before projecting. Cost includes hashing history and ancestry.
pub fn inspect(
    history: &SessionSnapshot,
    expected: &Order,
    record: Option<Trail<'_>>,
) -> Result<Observation, Error> {
    let after = approved_history(history, expected)?;
    let session = decision(after, expected)?;
    let executor = match record {
        None => Status::Missing,
        Some(r) if r.order == expected => classify(r.facts)?,
        Some(_) => return Err(Error::Stale),
    };
    if agrees(session, executor) {
        Ok(Observation { session, executor })
    } else {
        Err(Error::Conflict)
    }
}

fn agrees(session: SessionRecord, executor: Status) -> bool {
    use SessionRecord::*;
    use Status::*;
    match (session, executor) {
        (Settled(Disposition::NotStarted), Started) => false,
        (Settled(given), ConfirmedCleanup(d) | AwaitingCleanup(d)) => given == d,
        (Online { failed }, ConfirmedCleanup(d) | AwaitingCleanup(d)) => {
            failed != (d == Disposition::Succeeded)
        }
        _ => true,
    }
}

fn approval_index(job: &Order) -> Result<u64, Error> {
    let ids = [&job.source, &job.id, &job.plan, &job.executor];
    if job.generation == 0 || !ids.into_iter().all(|id| super::valid_id(id)) {
        return Err(Error::Invalid);
    }
    job.approval.revision().checked_sub(1).ok_or(Error::Invalid)
}

fn approved_history<'a>(history: &'a SessionSnapshot, job: &Order) -> Result<&'a [Entry], Error> {
    let at = approval_index(job)?;
    let suffix = history.since_checkpoint(&job.approval)?;
    let Some(Entry {
        action:
            Action::Decide {
                approve: true,
                proposal,
                ..
            },
        ..
    }) = history.since(at)?.first()
    else {
        return Err(Error::Stale);
    };
    let position = proposal.checked_sub(1).ok_or(Error::Corrupt)?;
    match history.since(position)?.first().map(|e| &e.action) {
        Some(Action::Propose { call, .. }) if call == &job.call => Ok(suffix),
        _ => Err(Error::Stale),
    }
}

// 会话已验证过转换。只看本次批准之后的最短片段，不从后续轮次倒推。
fn decision(after: &[Entry], job: &Order) -> Result<SessionRecord, Error> {
    let Some((entry, tail)) = after.split_first() else {
        return Ok(SessionRecord::Approved);
    };
    match &entry.action {
        Action::Result { call, failed, .. } if call == &job.call => {
            Ok(SessionRecord::Online { failed: *failed })
        }
        Action::Interrupt => interrupted(tail, job),
        _ => Err(Error::Stale),
    }
}

fn interrupted(tail: &[Entry], job: &Order) -> Result<SessionRecord, Error> {
    let mut actions = tail.iter().map(|e| &e.action).peekable();
    let noted = actions
        .next_if(|a| matches!(a, Action::Note { .. }))
        .is_some();
    match actions.next() {
        None => Ok(SessionRecord::Interrupted { noted }),
        Some(Action::Settled {
            decision,
            call,
            outcome,
        }) if *decision == job.approval.revision() && *call == job.call => {
            Ok(SessionRecord::Settled(*outcome))
        }
        _ => Err(Error::Stale),
    }
}

fn classify(facts: &[Fact]) -> Result<Status, Error> {
    use Disposition::{Cancelled, Failed, NotStarted, Succeeded};
    use Fact::*;
    match facts {
        [Reserved] => Ok(Status::Reserved),
        [Reserved, Dispatched] => Ok(Status::Dispatched),
        [Reserved, Dispatched, Started] => Ok(Status::Started),
        [Reserved, Finished(NotStarted), tail @ ..]
        | [Reserved, Dispatched, Finished(NotStarted), tail @ ..] => cleanup(NotStarted, tail),
        [
            Reserved,
            Dispatched,
            Started,
            Finished(d @ (Succeeded | Failed | Cancelled)),
            tail @ ..,
        ] => cleanup(*d, tail),
        _ => Err(Error::Corrupt),
    }
}
fn cleanup(outcome: Disposition, tail: &[Fact]) -> Result<Status, Error> {
    match tail {
        [] => Ok(Status::AwaitingCleanup(outcome)),
        [Fact::Cleaned] => Ok(Status::ConfirmedCleanup(outcome)),
        _ => Err(Error::Corrupt),
    }
}
