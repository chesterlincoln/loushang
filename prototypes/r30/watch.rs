//! 受信宿主可见的单运行窗口，不能下发给客户端。
use loushang::{
    agent::{Progress, RunMonitor},
    harness::{Action, Entry, Error, HistoryCheckpoint, SessionSnapshot},
};

#[derive(Clone, Eq, PartialEq)]
pub struct Origin {
    pub source: String,
    pub generation: u64,
    pub run: String,
    pub begin: HistoryCheckpoint,
}

pub struct Watch {
    origin: Origin,
    driver: Option<RunMonitor>,
}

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
pub struct Frame {
    pub cursor: Cursor,
    pub latest_reply: Option<u64>,
    pub ending: Option<Ending>,
    pub driver: Option<Progress>,
    pub jumped: bool,
}

fn valid(name: &str) -> bool {
    (1..=96).contains(&name.len())
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}

impl Watch {
    pub fn live(origin: Origin, driver: RunMonitor) -> Self {
        Self {
            origin,
            driver: Some(driver),
        }
    }
    pub fn history(origin: Origin) -> Self {
        Self {
            origin,
            driver: None,
        }
    }

    pub fn capture(
        &self,
        prior: Option<&Cursor>,
        read: impl FnOnce() -> Result<SessionSnapshot, Error>,
    ) -> Result<Frame, Error> {
        let key = &self.origin;
        let at = key.begin.revision().checked_sub(1).ok_or(Error::Invalid)?;
        if key.generation == 0 || !valid(&key.run) || !valid(&key.source) {
            return Err(Error::Invalid);
        }
        if prior.is_some_and(|p| p.origin != *key) {
            return Err(Error::Stale);
        }
        let driver = self.driver.as_ref().map(RunMonitor::snapshot);
        let event = driver.as_ref().map(|p| p.sequence);
        let jumped = match (prior.and_then(Cursor::event), event) {
            (Some(previous), Some(current)) => {
                current.checked_sub(previous).ok_or(Error::Stale)? > 1
            }
            _ => false,
        };
        let history = read()?;
        if self.driver.as_ref().map(|m| m.snapshot().sequence) != event {
            return Err(Error::Busy);
        }
        if let Some(p) = prior {
            history.since_checkpoint(&p.through)?;
        }
        let entries = history.since_checkpoint(&key.begin)?;
        if !matches!(
            history.since(at)?.first().map(|e| &e.action),
            Some(Action::Begin { .. })
        ) {
            return Err(Error::Stale);
        }
        let (latest_reply, ending) = locate(entries);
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
