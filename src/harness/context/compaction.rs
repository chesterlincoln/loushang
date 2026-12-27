//! Review a shorter rendition of a completed local prefix without changing history.
//!
//! Run on a bounded storage worker. The host owns exclusive publication, source
//! identity, permissions, and a private, durable copy of each confirmed record.
//! Neither the draft nor the record establishes permission to send or execute.
mod projection;
mod storage;
use super::{
    Item,
    reduction::{self, Cancellation, Coordinator, Reducer},
};
use crate::harness::{Error, HistoryCheckpoint, ResumeSelection, SessionDirectory, inputs};
use serde::{Deserialize, Serialize};
pub use storage::reopen;
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
pub enum Cause {
    Manual,
    Overflow,
}

/// One previously registered request. Retain the original history and queue
/// proofs independently. The immutable scope names both the data and recipient.
pub struct Job {
    pub session: String,
    pub id: String,
    pub scope: String,
    pub cause: Cause,
    pub history: HistoryCheckpoint,
    pub queue: Option<inputs::Checkpoint>,
    /// Last local entry, inclusive. Must be a successful Finish.
    pub through: u64,
    /// UTF-8 byte limit on the result, 1 through 32768.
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

/// Review the exact text before consuming it. Drop to discard.
#[must_use]
pub struct Draft {
    stop: Cancellation,
    job: Job,
    text: String,
}
/// Historical rendition only. Recheck authority and the remaining suffix before use.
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
    fn verify_current(&self, dir: &SessionDirectory) -> Result<(), Error> {
        let source = dir.prepare_resume(&dir.summary(&self.session)?)?;
        self.sources(&source, true).map(|_| ())
    }

    fn check(&self) -> Result<(), Error> {
        if !name(&self.id)
            || !name(&self.scope)
            || self.through == 0
            || self.through > self.history.revision()
            || !(1..=32768).contains(&self.bytes)
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }

    fn sources(
        &self,
        source: &ResumeSelection<'_>,
        exact: bool,
    ) -> Result<Option<inputs::View>, Error> {
        self.check()?;
        let tail = source.snapshot().since_checkpoint(&self.history)?;
        if exact && !tail.is_empty() {
            return Err(Error::Stale);
        }
        self.checked_queue(source, exact)
    }

    fn checked_queue(
        &self,
        source: &ResumeSelection<'_>,
        exact: bool,
    ) -> Result<Option<inputs::View>, Error> {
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

fn validate(job: &Job, text: &str) -> Result<(), Error> {
    if text.trim().is_empty() || text.contains('\0') || text.len() > job.bytes as usize {
        return Err(Error::Invalid);
    }
    Ok(())
}

/// Check summary-specific access before loading the authorized prefix. Share
/// one coordinator per session. A pre-cancelled request skips all callbacks.
/// The reducer sees a single UTF-8 item, one JSON array per line. The reducer
/// must recheck the actual destination, permission and limits at each send.
/// Report the output's real byte length as its estimate.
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
        projection::render(&job, &source)?
    };
    let reserve = u64::from(job.bytes);
    if input.len() as u64 <= reserve {
        return Err(Fault::NoGain);
    }

    let text = reduce(one, &job, input, reducer, stop).await?;
    Ok(Draft {
        stop: stop.clone(),
        job,
        text,
    })
}

async fn reduce(
    one: &Coordinator,
    job: &Job,
    input: String,
    reducer: &(impl Reducer<String> + Sync),
    stop: &Cancellation,
) -> Result<String, Fault> {
    let reserve = u64::from(job.bytes);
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
    let item = summary_item(result)?;
    validate(job, &item.content)?;
    if item.estimated != item.content.len() as u64 {
        return Err(Error::Invalid.into());
    }
    Ok(item.content)
}

fn summary_item(result: reduction::Run<'_, String>) -> Result<Item<String>, Fault> {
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
    Ok(item)
}

impl Draft {
    pub fn job(&self) -> &Job {
        &self.job
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    /// Under the host's publication lock, review and recheck the exact
    /// selection. Keep it stable through commit. On an uncertain write,
    /// reconcile the original operation, never regenerate or resubmit it.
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
        job.verify_current(dir)?;
        let raw = storage::encode(job, self.text)?;
        running(&self.stop)?;
        commit(&raw).map_err(Fault::Source)
    }
}
