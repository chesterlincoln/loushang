//! A trusted host owns live admission, registration and independent receipts.
//! These observations never authorize model or tool execution.
use super::{
    Action, Binding, Error, HistoryCheckpoint, ResumeSelection, Session, SessionDirectory, State,
    inputs::Checkpoint,
};
use std::{fs::File, path::Path};

mod record;
pub(super) use record::{FORMAT, managed, validate};

/// Independent, confirmed head. None means verified absence of a queue.
#[derive(Clone, Eq, PartialEq)]
pub struct Head {
    pub source: String,
    pub binding: Binding,
    pub writer: u64,
    pub history: HistoryCheckpoint,
    pub inputs: Option<Checkpoint>,
}
/// Host-frozen choice and input. Keep the full immutable choice in trusted storage.
#[derive(Clone, Eq, PartialEq)]
pub struct Intent {
    pub base: Head,
    pub id: String,
    pub next: u64,
    /// 不可改指的完整新绑定原件编号，不能只填模型名。
    pub choice: String,
    pub text: String,
}

/// Persist independently before delivering success. Never derive this from a visible log.
#[derive(Clone)]
pub struct Proof {
    pub intent: Intent,
    pub history: HistoryCheckpoint,
}

/// Trusted single-session host. Serialize changes with admission and disclosure.
/// Callbacks must be bounded, local and non-reentrant.
pub trait Access {
    /// 仅在单一主体与已选会话的受信范围内使用。
    fn readable(&self) -> bool;
    fn confirm(&self, head: &Head, opened: &File) -> bool;
    /// 对照独立意图、已结清的原写者代次与新许可。调用期间串行变更。
    fn authorized(&self, request: &Intent) -> bool;
    fn receipt(&self, op: &str) -> Option<&Proof>;
}

/// Only a newly published request can own a writer.
pub enum Admission {
    New(Box<Accepted>),
    Existing(u64),
}
/// The sole live writer. Dropping releases its lock without an interruption.
pub struct Accepted(Session, Proof);
impl Accepted {
    pub fn session(&self) -> &Session {
        &self.0
    }
    pub fn proof(&self) -> &Proof {
        &self.1
    }
}

fn guarded<T>(host: &impl Access, run: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    if !host.readable() {
        return Err(Error::Denied);
    }
    let value = run();
    if host.readable() {
        value
    } else {
        Err(Error::Denied)
    }
}

fn valid(id: &str) -> bool {
    id.len() <= 80 && super::valid_id(id)
}

impl Intent {
    fn key(&self) -> Result<String, Error> {
        if !record::valid_key(&self.id, self.base.writer, self.next, &self.choice) {
            return Err(Error::Invalid);
        }
        if !record::valid_text(&self.text) {
            return Err(Error::Invalid);
        }
        Ok(format!(
            "resume/1/{}/{}/{}/{}",
            self.id, self.base.writer, self.next, self.choice
        ))
    }
    fn action(&self) -> Action {
        Action::Begin {
            prompt: self.text.clone(),
        }
    }
}

fn directory(path: &Path, host: &impl Access, head: &Head) -> Result<SessionDirectory, Error> {
    SessionDirectory::scan_checked(path, |file| host.confirm(head, file))
}

enum Window {
    Current,
    Historical,
}

fn queue(selection: &ResumeSelection<'_>, head: &Head, window: Window) -> Result<(), Error> {
    let Some(mark) = &head.inputs else {
        return selection.require_absent_queue();
    };
    let now = selection.preview_inputs(mark)?;
    if matches!(window, Window::Current) && now.checkpoint() != *mark {
        return Err(Error::Stale);
    }
    Ok(())
}

fn select<'a>(
    dir: &'a SessionDirectory,
    head: &Head,
    window: Window,
) -> Result<ResumeSelection<'a>, Error> {
    let summary = dir.summary(&head.binding.session)?;
    if summary.binding() != &head.binding {
        return Err(Error::Binding);
    }
    let selection = dir.prepare_resume(&summary)?;
    selection.snapshot().since_checkpoint(&head.history)?;
    queue(&selection, head, window)?;
    Ok(selection)
}

fn exact(selection: &ResumeSelection<'_>, head: &Head) -> Result<State, Error> {
    let view = selection.snapshot();
    if view.revision() != head.history.revision() {
        return Err(Error::Stale);
    }
    Ok(view.state().clone())
}

/// Verify both heads without acquiring a writer or interrupting the previous turn.
pub fn preview(path: &Path, host: &impl Access, head: &Head) -> Result<State, Error> {
    guarded(host, || {
        let dir = directory(path, host, head)?;
        exact(&select(&dir, head, Window::Current)?, head)
    })
}

fn authorize(host: &impl Access, request: &Intent) -> Result<(), Error> {
    if host.receipt(&request.id).is_some() {
        return Err(Error::Conflict);
    }
    if !host.readable() || !host.authorized(request) {
        return Err(Error::Denied);
    }
    Ok(())
}

/// Commit only an authorized fresh intent on an idle, settled session.
/// On any error retain the original operation. Never infer absence or retry blindly.
pub fn commit(path: &Path, host: &impl Access, request: &Intent) -> Result<Admission, Error> {
    guarded(host, || {
        if let Some(proof) = host.receipt(&request.id) {
            if &proof.intent != request {
                return Err(Error::Conflict);
            }
            return position(path, host, proof).map(Admission::Existing);
        }
        let key = request.key()?;
        authorize(host, request)?;
        let head = &request.base;
        let dir = directory(path, host, head)?;
        let selection = select(&dir, head, Window::Current)?;
        let session = selection.continue_idle(&head.history, head.inputs.as_ref())?;
        publish(path, host, request, key, session)
            .map(Box::new)
            .map(Admission::New)
    })
}

fn publish(
    path: &Path,
    host: &impl Access,
    request: &Intent,
    key: String,
    mut session: Session,
) -> Result<Accepted, Error> {
    let entries = session.since(0)?;
    if record::occupied(entries, &request.id) {
        return Err(Error::Conflict);
    }
    if record::validate(entries, session.managed_from())? > request.base.writer {
        return Err(Error::Stale);
    }
    authorize(host, request)?;
    let receipt = session.continue_turn(&key, request.action(), request.base.inputs.as_ref())?;
    if !receipt.fresh {
        return Err(Error::Conflict);
    }
    confirm_publication(path, host, request, session, receipt.sequence)
}

fn confirm_publication(
    path: &Path,
    host: &impl Access,
    request: &Intent,
    session: Session,
    sequence: u64,
) -> Result<Accepted, Error> {
    let dir = directory(path, host, &request.base)?;
    let selected = select(&dir, &request.base, Window::Current)?;
    let view = selected.snapshot();
    if view.since(0)? != session.since(0)? {
        return Err(Error::Stale);
    }
    let history = view.history_checkpoint(sequence)?;
    Ok(Accepted(
        session,
        Proof {
            intent: request.clone(),
            history,
        },
    ))
}

/// Verify the original independent receipt and the protected local position.
/// Later growth does not authorize replay.
pub fn lookup(path: &Path, host: &impl Access, op: &str) -> Result<u64, Error> {
    guarded(host, || {
        let proof = host.receipt(op).ok_or(Error::Stale)?;
        if op != proof.intent.id {
            return Err(Error::Conflict);
        }
        position(path, host, proof)
    })
}

fn position(path: &Path, host: &impl Access, proof: &Proof) -> Result<u64, Error> {
    if !host.readable() {
        return Err(Error::Denied);
    }
    let head = &proof.intent.base;
    let dir = directory(path, host, head)?;
    let selected = select(&dir, head, Window::Historical)?;
    check(&selected, proof)
}

fn check(selection: &ResumeSelection<'_>, proof: &Proof) -> Result<u64, Error> {
    let view = selection.snapshot();
    let intent = &proof.intent;
    view.since_checkpoint(&proof.history)?;
    let first = view
        .since(intent.base.history.revision())?
        .first()
        .ok_or(Error::Stale)?;
    if view.managed_from.is_none_or(|start| start > first.sequence)
        || first.sequence != proof.history.revision()
        || first.op != intent.key()?
        || first.action != intent.action()
    {
        return Err(Error::Conflict);
    }
    Ok(first.sequence)
}
