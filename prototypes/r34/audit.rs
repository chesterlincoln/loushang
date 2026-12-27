//! D50。独立消费原型，输入均已获准读取，不能据此签认或重新启动。
use loushang::harness::{Action, Disposition, Entry, Error, HistoryCheckpoint, SessionSnapshot};

/// 受信保管人分开留存。plan 指向不可改指的完整操作描述。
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
pub enum Fact {
    Reserved,
    Dispatched,
    Started,
    Finished(Disposition),
    Cleaned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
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

pub struct Trail<'a> {
    pub order: &'a Order,
    pub facts: &'a [Fact],
}

/// 输入须来自两份独立的已授权原件。核对通过不赋权，不能用于签认。
pub fn inspect(
    history: &SessionSnapshot,
    expected: &Order,
    record: Option<Trail<'_>>,
) -> Result<Observation, Error> {
    let suffix = history.since_checkpoint(&expected.approval)?;
    validate(history, expected)?;
    let session = decision(suffix, expected)?;
    let executor = match record {
        None => Status::Missing,
        Some(r) if r.order == expected => classify(r.facts)?,
        Some(_) => return Err(Error::Stale),
    };
    // 已确认启动即可排除“未启动”，无需等到收到终态。
    if session == SessionRecord::Settled(Disposition::NotStarted) && executor == Status::Started {
        return Err(Error::Conflict);
    }
    if let Status::ConfirmedCleanup(d) | Status::AwaitingCleanup(d) = executor {
        let matches = match session {
            SessionRecord::Settled(given) => given == d,
            SessionRecord::Online { failed } => failed != (d == Disposition::Succeeded),
            _ => true,
        };
        if !matches {
            return Err(Error::Conflict);
        }
    }
    Ok(Observation { session, executor })
}

fn valid(s: &str) -> bool {
    (1..=96).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn validate(history: &SessionSnapshot, job: &Order) -> Result<(), Error> {
    if job.generation == 0
        || ![&job.source, &job.id, &job.plan, &job.executor]
            .into_iter()
            .all(|s| valid(s))
    {
        return Err(Error::Invalid);
    }
    let at = job
        .approval
        .revision()
        .checked_sub(1)
        .ok_or(Error::Invalid)?;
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
        Some(Action::Propose { call, .. }) if call == &job.call => Ok(()),
        _ => Err(Error::Stale),
    }
}

// 会话已验证过转换。只看本次批准之后的最短片段，不从后续轮次倒推。
fn decision(after: &[Entry], job: &Order) -> Result<SessionRecord, Error> {
    use Action::*;
    match after.split_first() {
        None => Ok(SessionRecord::Approved),
        Some((
            Entry {
                action: Result { call, failed, .. },
                ..
            },
            _,
        )) if call == &job.call => Ok(SessionRecord::Online { failed: *failed }),
        Some((
            Entry {
                action: Interrupt, ..
            },
            tail,
        )) => {
            let noted = matches!(tail.first().map(|e| &e.action), Some(Note { .. }));
            match tail.get(usize::from(noted)).map(|e| &e.action) {
                None => Ok(SessionRecord::Interrupted { noted }),
                Some(Settled {
                    decision,
                    call,
                    outcome,
                }) if *decision == job.approval.revision() && *call == job.call => {
                    Ok(SessionRecord::Settled(*outcome))
                }
                _ => Err(Error::Stale),
            }
        }
        _ => Err(Error::Stale),
    }
}

fn classify(facts: &[Fact]) -> Result<Status, Error> {
    use Disposition::NotStarted;
    use Fact::*;
    match facts {
        [Reserved] => Ok(Status::Reserved),
        [Reserved, Dispatched] => Ok(Status::Dispatched),
        [Reserved, Dispatched, Started] => Ok(Status::Started),
        [Reserved, Finished(NotStarted), tail @ ..]
        | [Reserved, Dispatched, Finished(NotStarted), tail @ ..] => cleanup(NotStarted, tail),
        [Reserved, Dispatched, Started, Finished(d), tail @ ..] if *d != NotStarted => {
            cleanup(*d, tail)
        }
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
