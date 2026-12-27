//! 仅供可信宿主的 R21 合约替身。以既有会话实现一次本地追加。
use loushang::harness::{
    Action, Binding, Error, HistoryCheckpoint, ResumeSelection, Session, SessionDirectory, State,
    inputs::Checkpoint,
};
use std::{
    fs::{self, File},
    io,
    path::Path,
};

#[derive(Clone, Eq, PartialEq)]
pub struct Head {
    pub source: String,
    pub binding: Binding,
    pub writer: u64,
    pub history: HistoryCheckpoint,
    pub inputs: Option<Checkpoint>,
}
#[derive(Clone, Eq, PartialEq)]
pub struct Intent {
    pub base: Head,
    pub id: String,
    pub next: u64,
    /// 不可改指的完整新绑定原件编号，不能只填模型名。
    pub choice: String,
    pub text: String,
}

#[derive(Clone)]
pub struct Proof {
    pub intent: Intent,
    pub history: HistoryCheckpoint,
}

pub trait Access {
    /// 仅在单一主体与已选会话的受信范围内使用。
    fn readable(&self) -> bool;
    fn confirm(&self, head: &Head, opened: &File) -> bool;
    /// 对照独立意图、已结清的原写者代次与新许可。调用期间串行变更。
    fn authorized(&self, request: &Intent) -> bool;
    fn receipt(&self, op: &str) -> Option<&Proof>;
}

pub enum Admission {
    New(Box<Accepted>),
    Existing(u64),
}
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
    (1..=80).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}

impl Intent {
    fn key(&self) -> Result<String, Error> {
        if !valid(&self.id) || !valid(&self.choice) || self.next <= self.base.writer {
            return Err(Error::Invalid);
        }
        if self.text.len() > 16384 || self.text.trim().is_empty() {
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

// 已声明无队列也须查证。替身仅支持独占稳定目录，正式实现由存储原位核对。
fn absent(path: &Path, id: &str) -> Result<(), Error> {
    match fs::symlink_metadata(path.join(format!("{id}.inputs"))) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err(Error::Stale),
    }
}

fn directory(path: &Path, host: &impl Access, head: &Head) -> Result<SessionDirectory, Error> {
    SessionDirectory::scan_checked(path, |file| host.confirm(head, file))
}

enum Window {
    Current,
    Historical,
}

fn queue(
    path: &Path,
    selection: &ResumeSelection<'_>,
    head: &Head,
    window: Window,
) -> Result<(), Error> {
    let Some(mark) = &head.inputs else {
        return absent(path, &head.binding.session);
    };
    let now = selection.preview_inputs(mark)?;
    if matches!(window, Window::Current) && now.checkpoint() != *mark {
        return Err(Error::Stale);
    }
    Ok(())
}

fn select<'a>(
    path: &Path,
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
    queue(path, &selection, head, window)?;
    Ok(selection)
}

fn exact(selection: &ResumeSelection<'_>, head: &Head) -> Result<State, Error> {
    let view = selection.snapshot();
    if view.revision() != head.history.revision() {
        return Err(Error::Stale);
    }
    Ok(view.state().clone())
}

pub fn preview(path: &Path, host: &impl Access, head: &Head) -> Result<State, Error> {
    guarded(host, || {
        let dir = directory(path, host, head)?;
        exact(&select(path, &dir, head, Window::Current)?, head)
    })
}

fn take(path: &Path, selection: ResumeSelection<'_>, head: &Head) -> Result<Session, Error> {
    if exact(&selection, head)? != State::Idle {
        return Err(Error::State);
    }
    if let Some(mark) = &head.inputs {
        return selection.resume_at_inputs(mark);
    }
    let session = selection.resume()?;
    absent(path, &head.binding.session)?;
    Ok(session)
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
        let selection = select(path, &dir, head, Window::Current)?;
        let session = take(path, selection, head)?;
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
    let prefix = format!("resume/1/{}/", request.id);
    if session.since(0)?.iter().any(|e| e.op.starts_with(&prefix)) {
        return Err(Error::Conflict);
    }
    authorize(host, request)?;
    let receipt = session.apply(&key, request.action())?;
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
    let selected = select(path, &dir, &request.base, Window::Current)?;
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
    let selected = select(path, &dir, head, Window::Historical)?;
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
    if first.sequence != proof.history.revision()
        || first.op != intent.key()?
        || first.action != intent.action()
    {
        return Err(Error::Conflict);
    }
    Ok(first.sequence)
}
