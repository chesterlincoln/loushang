//! 受信宿主可见的单运行窗口，不能下发给客户端。
//! 每次读取一份完整状态，永不消费 Agent 的事件，永不改动会话。
use super::{Action, Entry, Error, HistoryCheckpoint, SessionSnapshot, valid_id};
use crate::agent::{Progress, RunMonitor};

/// Independent registration of one original local Begin with one driver.
/// Never infer this identity from a connection, a title or an observed event.
#[derive(Clone, Eq, PartialEq)]
pub struct Origin {
    pub source: String,
    pub generation: u64,
    pub run: String,
    pub begin: HistoryCheckpoint,
}

/// A view of one registered run, independent of the reader's connection.
pub struct Watch {
    origin: Origin,
    driver: Option<RunMonitor>,
}

/// Server-side continuity evidence. Treat the entire value as sensitive.
pub struct Cursor {
    origin: Origin,
    through: HistoryCheckpoint,
    event: Option<u64>,
}

impl Cursor {
    pub fn origin(&self) -> &Origin {
        &self.origin
    }
    pub fn through(&self) -> &HistoryCheckpoint {
        &self.through
    }
    pub fn event(&self) -> Option<u64> {
        self.event
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ending {
    Finished { at: u64, success: bool },
    Interrupted { at: u64 },
}

#[non_exhaustive]
/// A read-only view, not a delivery receipt, durable acknowledgement or work outcome.
pub struct Frame {
    pub cursor: Cursor,
    /// Last local Assistant sequence for this Begin, even for a tool-only reply.
    pub latest_reply: Option<u64>,
    pub ending: Option<Ending>,
    /// Transient progress. None means no live source, not termination.
    pub driver: Option<Progress>,
    /// Two comparable observations skipped at least one progress event.
    pub jumped: bool,
}

impl Origin {
    fn begin_index(&self) -> Result<u64, Error> {
        if self.generation == 0 || !valid_id(&self.run) || !valid_id(&self.source) {
            return Err(Error::Invalid);
        }
        self.begin.revision().checked_sub(1).ok_or(Error::Invalid)
    }

    fn entries<'a>(&self, history: &'a SessionSnapshot, at: u64) -> Result<&'a [Entry], Error> {
        let entries = history.since_checkpoint(&self.begin)?;
        match history.since(at)?.first().map(|e| &e.action) {
            Some(Action::Begin { .. }) => Ok(entries),
            _ => Err(Error::Stale),
        }
    }
}

impl Watch {
    /// Register only the matching monitor when the trusted scheduler creates it.
    /// A monitor carries no source identity. Do not attach a replacement driver.
    pub fn live(origin: Origin, driver: RunMonitor) -> Self {
        Self {
            origin,
            driver: Some(driver),
        }
    }
    /// Query the historical record alone, for example after a restart.
    pub fn history(origin: Origin) -> Self {
        Self {
            origin,
            driver: None,
        }
    }

    fn progress(&self) -> Option<Progress> {
        self.driver.as_ref().map(RunMonitor::snapshot)
    }

    fn stable_snapshot(
        &self,
        event: Option<u64>,
        read: impl FnOnce() -> Result<SessionSnapshot, Error>,
    ) -> Result<SessionSnapshot, Error> {
        let history = read()?;
        if self.progress().map(|p| p.sequence) != event {
            return Err(Error::Busy);
        }
        Ok(history)
    }

    /// Read once on a storage worker. Before and after capture the host must
    /// verify permissions, the original binding, queue and latest source head.
    /// On Busy use a bounded retry or fall back to history. Never advance the
    /// installed cursor on failure. Serialize installation per connection.
    pub fn capture(
        &self,
        prior: Option<&Cursor>,
        read: impl FnOnce() -> Result<SessionSnapshot, Error>,
    ) -> Result<Frame, Error> {
        let key = &self.origin;
        let at = key.begin_index()?;
        if prior.is_some_and(|p| p.origin != *key) {
            return Err(Error::Stale);
        }
        let driver = self.progress();
        let event = driver.as_ref().map(|p| p.sequence);
        let jumped = skipped(prior.and_then(Cursor::event), event)?;
        let history = self.stable_snapshot(event, read)?;
        if let Some(p) = prior {
            history.since_checkpoint(&p.through)?;
        }
        let (latest_reply, ending) = locate(key.entries(&history, at)?);
        let cursor = Cursor {
            origin: key.clone(),
            through: history.history_checkpoint(history.revision())?,
            event,
        };
        Ok(Frame {
            cursor,
            latest_reply,
            ending,
            driver,
            jumped,
        })
    }
}

fn skipped(prior: Option<u64>, current: Option<u64>) -> Result<bool, Error> {
    match (prior, current) {
        (Some(a), Some(b)) => Ok(b.checked_sub(a).ok_or(Error::Stale)? > 1),
        _ => Ok(false),
    }
}

fn locate(entries: &[Entry]) -> (Option<u64>, Option<Ending>) {
    let mut reply = None;
    for e in entries {
        let at = e.sequence;
        match &e.action {
            Action::Assistant { .. } => reply = Some(at),
            Action::Finish { success, .. } => {
                return (
                    reply,
                    Some(Ending::Finished {
                        at,
                        success: *success,
                    }),
                );
            }
            Action::Interrupt => return (reply, Some(Ending::Interrupted { at })),
            Action::Begin { .. } => break,
            _ => {}
        }
    }
    (reply, None)
}
