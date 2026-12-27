//! Local black-box trial on verified session selections. Trusted hosts only.
use super::{
    Item,
    reduction::{self, Cancellation, Coordinator, Reducer},
};
use crate::harness::{Action, Error, HistoryCheckpoint, ResumeSelection, SessionDirectory, inputs};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
pub enum Cause {
    Manual,
    Overflow,
}

pub struct Job {
    pub session: String,
    pub id: String,
    pub scope: String,
    pub cause: Cause,
    pub history: HistoryCheckpoint,
    pub queue: Option<inputs::Checkpoint>,
    pub through: u64,
    pub bytes: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Source(Error),
    Reduction(reduction::Error),
    Cancelled,
    NoGain,
}
impl From<Error> for Fault {
    fn from(err: Error) -> Self {
        Self::Source(err)
    }
}
impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "compaction: {self:?}")
    }
}
impl std::error::Error for Fault {}

pub struct Draft {
    stop: Cancellation,
    job: Job,
    text: String,
}
pub struct Summary {
    job: Job,
    text: String,
}
impl Summary {
    pub fn job(&self) -> &Job {
        &self.job
    }
    pub fn text(&self) -> &str {
        &self.text
    }
}

const LIMIT: usize = 1024 * 1024;
const MAX_RECORD: usize = 256 * 1024;

fn name(s: &str) -> bool {
    (1..=96).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-_".contains(&b))
}
fn running(token: &Cancellation) -> Result<(), Fault> {
    if token.is_cancelled() {
        Err(Fault::Cancelled)
    } else {
        Ok(())
    }
}

impl Job {
    fn sources(
        &self,
        source: &ResumeSelection<'_>,
        exact: bool,
    ) -> Result<Option<inputs::View>, Error> {
        if !name(&self.id)
            || !name(&self.scope)
            || self.through == 0
            || self.through > self.history.revision()
            || !(1..=32768).contains(&self.bytes)
        {
            return Err(Error::Invalid);
        }
        let tail = source.snapshot().since_checkpoint(&self.history)?;
        if exact && !tail.is_empty() {
            return Err(Error::Stale);
        }
        match &self.queue {
            Some(known) => {
                let queue = source.preview_inputs(known)?;
                if exact && queue.checkpoint() != *known {
                    return Err(Error::Stale);
                }
                Ok(Some(queue))
            }
            None => {
                source.require_absent_queue()?;
                Ok(None)
            }
        }
    }
}

// The selected prefix is one unit. Do not split a tool batch, an approval
// or a subsequent clarification from the turn it belongs to.
fn projected(job: &Job, source: &ResumeSelection<'_>) -> Result<String, Error> {
    let queue = job.sources(source, true)?;
    let accepted: BTreeMap<_, _> = queue.iter().flat_map(|q| q.committed()).collect();
    let n = usize::try_from(job.through).map_err(|_| Error::Invalid)?;
    let selected = source.snapshot().since(0)?.get(..n).ok_or(Error::Invalid)?;
    if !matches!(
        selected.last().map(|e| &e.action),
        Some(Action::Finish { success: true, .. })
    ) {
        return Err(Error::State);
    }
    let mut data = vec![0; LIMIT];
    let mut out = Cursor::new(&mut data[..]);
    for entry in selected {
        use Action::*;
        let value = match &entry.action {
            Begin { prompt } => serde_json::to_writer(&mut out, &("user", prompt)),
            Assistant { text, calls } => {
                serde_json::to_writer(&mut out, &("assistant", text, calls))
            }
            Observe {
                call,
                content,
                failed,
            }
            | Result {
                call,
                content,
                failed,
            } => serde_json::to_writer(&mut out, &("tool", call, content, failed)),
            Input(_) => {
                let record = accepted.get(&entry.sequence).ok_or(Error::Stale)?;
                let inputs::Change::Submit { text, .. } = &record.request.change else {
                    return Err(Error::Stale);
                };
                serde_json::to_writer(&mut out, &("user", text))
            }
            Decide {
                proposal,
                approve: false,
                ..
            } => {
                let index = proposal
                    .checked_sub(1)
                    .and_then(|n| usize::try_from(n).ok())
                    .ok_or(Error::Corrupt)?;
                let Some(Propose { call, .. }) = selected.get(index).map(|entry| &entry.action)
                else {
                    return Err(Error::Corrupt);
                };
                serde_json::to_writer(&mut out, &("declined", call))
            }
            Propose { .. }
            | Decide { approve: true, .. }
            | Rename { .. }
            | Finish { success: true, .. } => {
                continue;
            }
            _ => return Err(Error::State),
        };
        value.map_err(|_| Error::Capacity)?;
        out.write_all(b"\n").map_err(|_| Error::Capacity)?;
    }
    let len = out.position() as usize;
    data.truncate(len);
    String::from_utf8(data).map_err(|_| Error::Corrupt)
}

fn validate(job: &Job, text: &str) -> Result<(), Error> {
    if text.trim().is_empty() || text.contains('\0') || text.len() > job.bytes as usize {
        return Err(Error::Invalid);
    }
    Ok(())
}

pub async fn prepare(
    one: &Coordinator,
    job: Job,
    dir: &SessionDirectory,
    authorize: impl FnOnce(&Job) -> bool,
    reducer: &(impl Reducer<String> + Sync),
    stop: &Cancellation,
) -> Result<Draft, Fault> {
    running(stop)?;
    if !authorize(&job) {
        return Err(Error::Denied.into());
    }
    let input = {
        let source = dir.prepare_resume(&dir.summary(&job.session)?)?;
        projected(&job, &source)?
    };
    let reserve = u64::from(job.bytes);
    if input.len() as u64 <= reserve {
        return Err(Fault::NoGain);
    }
    let items = [Item::new("source", input.len() as u64, input)];
    let request = reduction::Request {
        items: &items,
        previous: None,
        strategy: reduction::Strategy::Rolling { reserve },
        target: reserve,
        reason: match job.cause {
            Cause::Manual => "manual",
            Cause::Overflow => "overflow",
        },
        failure: reduction::FailurePolicy::Raise,
        overflow: reduction::OverflowPolicy::Raise,
    };
    let result = one
        .run(request, reducer, stop)
        .await
        .map_err(Fault::Reduction)?;
    running(stop)?;
    let proposal = match result {
        reduction::Run::Ready(p) => p,
        reduction::Run::Aborted => return Err(Fault::Cancelled),
        reduction::Run::Kept(_) | reduction::Run::Overflow { .. } => {
            return Err(Error::State.into());
        }
    };
    let reduction::Prefix::New(item) = proposal.prefix else {
        return Err(Fault::NoGain);
    };
    validate(&job, &item.content)?;
    if item.estimated != item.content.len() as u64 {
        return Err(Error::Invalid.into());
    }
    Ok(Draft {
        stop: stop.clone(),
        job,
        text: item.content,
    })
}

// Opaque format. The archive is supplied by the trusted host, never the client.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    session: String,
    format: u8,
    id: String,
    scope: String,
    cause: Cause,
    history: HistoryCheckpoint,
    queue: Option<(String, u64, [u8; 32])>,
    through: u64,
    bytes: u32,
    text: String,
}

impl Draft {
    pub fn job(&self) -> &Job {
        &self.job
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn confirm(
        self,
        dir: &SessionDirectory,
        scope: &str,
        approve: impl FnOnce(&Job, &str) -> bool,
        commit: impl FnOnce(&[u8]) -> Result<(), Error>,
    ) -> Result<(), Fault> {
        running(&self.stop)?;
        let job = self.job;
        if job.scope != scope {
            return Err(Error::Stale.into());
        }
        if !approve(&job, &self.text) {
            return Err(Error::Denied.into());
        }
        running(&self.stop)?;
        let source = dir.prepare_resume(&dir.summary(&job.session)?)?;
        job.sources(&source, true)?;
        let saved = Saved {
            session: job.session,
            format: 1,
            id: job.id,
            scope: job.scope,
            cause: job.cause,
            history: job.history,
            queue: job.queue.map(|q| (q.identity, q.position, q.digest)),
            through: job.through,
            bytes: job.bytes,
            text: self.text,
        };
        let raw = serde_json::to_vec(&saved).map_err(|_| Error::Invalid)?;
        if raw.len() > MAX_RECORD {
            return Err(Error::Capacity.into());
        }
        running(&self.stop)?;
        commit(&raw)?;
        Ok(())
    }
}

pub fn reopen(
    dir: &SessionDirectory,
    id: &str,
    scope: &str,
    confirmed: &[u8],
) -> Result<Summary, Error> {
    if confirmed.len() > MAX_RECORD {
        return Err(Error::Capacity);
    }
    if confirmed.first() != Some(&b'{') {
        return Err(Error::Corrupt);
    }
    let saved: Saved = serde_json::from_slice(confirmed).map_err(|_| Error::Corrupt)?;
    if saved.format != 1 {
        return Err(Error::Version);
    }
    if saved.id != id || saved.scope != scope {
        return Err(Error::Stale);
    }
    let job = Job {
        session: saved.session,
        id: saved.id,
        scope: saved.scope,
        cause: saved.cause,
        history: saved.history,
        queue: saved
            .queue
            .map(|(identity, position, digest)| inputs::Checkpoint {
                identity,
                position,
                digest,
            }),
        through: saved.through,
        bytes: saved.bytes,
    };
    let source = dir.prepare_resume(&dir.summary(&job.session)?)?;
    job.sources(&source, false)?;
    validate(&job, &saved.text)?;
    Ok(Summary {
        job,
        text: saved.text,
    })
}
