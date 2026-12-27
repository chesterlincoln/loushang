//! Single-session application service. Only the trusted host can issue a writer.
use std::sync::{Arc, Mutex, MutexGuard};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Running,
    Pending(u64),
    Stopping,
    Unresolved,
    Fault,
    Closed,
}
#[derive(Clone, Debug)]
pub struct Line {
    pub sequence: u64,
    pub kind: String,
    pub text: String,
}
#[derive(Clone, Debug)]
pub struct View {
    pub cursor: u64,
    pub lines: Vec<Line>,
    pub phase: Phase,
    pub preview: Option<String>,
    pub draft: String,
    pub status: String,
    pub owner: bool,
    /// Whether this unresolved execution already has its single operator note.
    pub note_recorded: bool,
    pub work: crate::harness::work::Work,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Error {
    Unavailable,
    Denied,
    Conflict,
    Busy,
    Stale,
    Invalid,
    /// Reconfigure the turn explicitly before opening this service.
    StrictPairingRequired,
    Closed,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "application {self:?}")
    }
}
impl std::error::Error for Error {}
pub mod catalog;
pub mod history;
mod interaction;
pub mod selection;
pub use interaction::InteractionEnd;
mod service;
use service::Inner;

pub struct App {
    _grant: Option<Arc<service::Grant>>,
    inner: Arc<Mutex<Inner>>,
}
#[derive(Clone)]
pub struct Client {
    inner: Arc<Mutex<Inner>>,
    writer: Option<Uuid>,
}
fn lock(state: &Mutex<Inner>) -> Result<MutexGuard<'_, Inner>, Error> {
    state.lock().map_err(|_| Error::Unavailable)
}
impl App {
    pub fn observer(&self) -> Client {
        Client {
            inner: self.inner.clone(),
            writer: None,
        }
    }
    pub fn take_control(&self) -> Result<Client, Error> {
        let mut inner = lock(&self.inner)?;
        if inner.closing || inner.phase == Phase::Closed {
            return Err(Error::Closed);
        }
        inner.verify()?;
        inner.stop();
        inner.writer = Uuid::new_v4();
        Ok(Client {
            inner: self.inner.clone(),
            writer: Some(inner.writer),
        })
    }
}
impl Client {
    fn owner(&self) -> Result<MutexGuard<'_, Inner>, Error> {
        let state = lock(&self.inner)?;
        if state.closing || state.phase == Phase::Closed {
            return Err(Error::Closed);
        }
        if self.writer != Some(state.writer) {
            return Err(Error::Denied);
        }
        Ok(state)
    }
    pub fn view(&self, after: u64) -> Result<View, Error> {
        let s = lock(&self.inner)?;
        s.verify_view()?;
        let cursor = s.cursor_after(after)?;
        let view = View {
            cursor,
            lines: s
                .lines
                .iter()
                .filter(|l| l.sequence > after)
                .cloned()
                .collect(),
            phase: s.phase.clone(),
            note_recorded: s.note_recorded(),
            draft: s.draft.clone(),
            status: s.status.label().into(),
            preview: s.preview.clone(),
            owner: !s.closing && Some(s.writer) == self.writer,
            work: s.work(),
        };
        s.verify_view()?;
        Ok(view)
    }
    pub fn cancel(&self) -> Result<(), Error> {
        self.owner()?.stop();
        Ok(())
    }
}
