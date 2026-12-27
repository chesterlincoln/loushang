//! D60 only. A cooperative process and a small serialized test double for D53.
use super::{
    Disposition, Error, Execution, Session, SessionDirectory,
    continuation::Head,
    execution_audit::Fact,
    governance::{
        Outcome, Run,
        approval::Impact,
        control::{ExecutionGate, Scope},
    },
};
use crate::{
    agent::Failure,
    ai::{Cancellation, ToolCall},
};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Right {
    Admit,
    Read,
    Record,
    Settle,
}

#[derive(Clone)]
pub struct Site {
    pub project: PathBuf,
    pub sessions: PathBuf,
    pub registry: PathBuf,
    pub depot: PathBuf,
    pub owner: PathBuf,
}

#[derive(Clone)]
pub struct Job {
    pub base: Head,
    pub id: String,
    pub executor: String,
    pub plan: String,
    pub call: String,
}

/// Private, trusted registration. Only the selector in job is used for reopening.
pub struct Proposal {
    pub job: Job,
    pub summary: String,
    pub version: String,
    pub impact: Impact,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
enum Step {
    Reserved,
    Dispatched,
    Started,
    Finished(Disposition),
    Cleaned,
}

impl From<Step> for Fact {
    fn from(value: Step) -> Self {
        match value {
            Step::Reserved => Self::Reserved,
            Step::Dispatched => Self::Dispatched,
            Step::Started => Self::Started,
            Step::Finished(d) => Self::Finished(d),
            Step::Cleaned => Self::Cleaned,
        }
    }
}

fn next(last: Option<Step>, step: Step) -> bool {
    use Step::*;
    match (last, step) {
        (None, Reserved)
        | (Some(Reserved), Dispatched)
        | (Some(Dispatched), Started)
        | (Some(Finished(_)), Cleaned) => true,
        (Some(Started), Finished(d)) => d != Disposition::NotStarted,
        _ => false,
    }
}

type Key = (u64, u64);
fn key(file: &File) -> Result<Key, Error> {
    let m = file.metadata().map_err(|_| Error::Io)?;
    Ok((m.dev(), m.ino()))
}
fn open(path: &Path) -> Result<File, Error> {
    File::open(path).map_err(|_| Error::Io)
}

impl Site {
    fn keys(&self) -> Result<Vec<Key>, Error> {
        [
            &self.project,
            &self.sessions,
            &self.registry,
            &self.depot,
            &self.owner,
        ]
        .iter()
        .map(|p| key(&open(p)?))
        .collect()
    }
}

impl Job {
    fn encode(&self) -> Result<Vec<u8>, Error> {
        let b = &self.base;
        let queue = b
            .inputs
            .as_ref()
            .map(|i| (&i.identity, i.position, i.digest));
        serde_json::to_vec(&(
            &b.binding,
            &b.source,
            b.writer,
            &b.history,
            queue,
            &self.id,
            &self.executor,
            &self.plan,
            &self.call,
        ))
        .map_err(|_| Error::Io)
    }
}

#[derive(Serialize, Deserialize)]
struct StandIn {
    origins: Vec<Key>,
    job: Vec<u8>,
    steps: Vec<Step>,
}

impl StandIn {
    fn new(site: &Site, job: &Job) -> Result<Self, Error> {
        let state = Self {
            origins: site.keys()?,
            job: job.encode()?,
            steps: vec![],
        };
        let bytes = serde_json::to_vec(&state).map_err(|_| Error::Io)?;
        let mut file =
            File::create_new(site.registry.join("fake")).map_err(|e| match e.kind() {
                std::io::ErrorKind::AlreadyExists => Error::Conflict,
                _ => Error::Io,
            })?;
        std::io::Write::write_all(&mut file, &bytes).map_err(|_| Error::Io)?;
        Ok(state)
    }

    fn reopen(site: &Site, job: &Job) -> Result<Self, Error> {
        use std::io::Read;
        let mut data = vec![];
        open(&site.registry.join("fake"))?
            .take(65536)
            .read_to_end(&mut data)
            .map_err(|_| Error::Io)?;
        let state: Self = serde_json::from_slice(&data).map_err(|_| Error::Corrupt)?;
        if state.job != job.encode()? || state.origins != site.keys()? {
            return Err(Error::Stale);
        }
        Ok(state)
    }
}

struct Shared {
    site: Site,
    job: Job,
    access: Box<dyn Fn(Right) -> bool + Send + Sync>,
    lock: File,
    state: Mutex<StandIn>,
    original: Mutex<Option<Execution>>,
}

pub struct Custody(Arc<Shared>);
pub struct Admission<'a> {
    shared: Arc<Shared>,
    gate: &'a ExecutionGate,
    registered: &'a Proposal,
}
pub struct Recorder<'a>(&'a Shared, File);

impl Drop for Shared {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

impl Shared {
    fn access(&self, right: Right) -> Result<(), Error> {
        if !(self.access)(right) {
            return Err(Error::Denied);
        }
        let state = self.state.lock().map_err(|_| Error::State)?;
        if self.site.keys()? != state.origins || self.job.encode()? != state.job {
            return Err(Error::Stale);
        }
        Ok(())
    }

    fn push(&self, step: Step, prior: Option<Step>) -> Result<(), Error> {
        let mut state = self.state.lock().map_err(|_| Error::State)?;
        let last = state.steps.last().copied();
        let legal = match prior {
            None => next(last, step),
            Some(expected) => last == Some(expected),
        };
        if !legal {
            return Err(Error::State);
        }
        state.steps.push(step);
        self.persist(&mut state)
    }

    fn persist(&self, state: &mut StandIn) -> Result<(), Error> {
        Self::save(&self.site, state).inspect_err(|_| {
            state.steps.pop();
        })
    }

    fn save(site: &Site, state: &StandIn) -> Result<(), Error> {
        let bytes = serde_json::to_vec(state).map_err(|_| Error::Io)?;
        fs::write(site.registry.join("fake"), bytes).map_err(|_| Error::Io)
    }
}

impl Custody {
    pub fn reserve<'a>(
        site: Site,
        proposal: &'a Proposal,
        gate: &'a ExecutionGate,
        access: impl Fn(Right) -> bool + Send + Sync + 'static,
    ) -> Result<(Self, Admission<'a>), Error> {
        if !access(Right::Admit) || !access(Right::Record) || gate.scope() != Ok(Scope::Execute) {
            return Err(Error::Denied);
        }
        let shared = Self::connect(site, proposal.job.clone(), Box::new(access), true)?;
        let permit = Admission {
            shared: shared.0.clone(),
            gate,
            registered: proposal,
        };
        Ok((shared, permit))
    }

    pub fn open(
        site: Site,
        job: Job,
        access: impl Fn(Right) -> bool + Send + Sync + 'static,
    ) -> Result<Self, Error> {
        if ![Right::Read, Right::Record, Right::Settle]
            .into_iter()
            .any(&access)
        {
            return Err(Error::Denied);
        }
        Self::connect(site, job, Box::new(access), false)
    }

    fn connect(
        site: Site,
        job: Job,
        access: Box<dyn Fn(Right) -> bool + Send + Sync>,
        fresh: bool,
    ) -> Result<Self, Error> {
        if job.base.writer == 0
            || ![
                &job.base.source,
                &job.base.binding.session,
                &job.executor,
                &job.plan,
                &job.id,
            ]
            .iter()
            .all(|s| super::valid_id(s))
        {
            return Err(Error::Invalid);
        }
        let lock = open(&site.registry)?;
        lock.try_lock().map_err(|_| Error::Busy)?;
        let state = if fresh {
            StandIn::new(&site, &job)?
        } else {
            StandIn::reopen(&site, &job)?
        };
        Ok(Self(Arc::new(Shared {
            site,
            job,
            access,
            lock,
            state: Mutex::new(state),
            original: Mutex::new(None),
        })))
    }

    pub fn recorder(&self, owner: File) -> Result<Recorder<'_>, Error> {
        let recorder = Recorder(&self.0, owner);
        recorder.verify()?;
        Ok(recorder)
    }
}

impl Admission<'_> {
    fn verify_writer(&self, session: &mut Session) -> Result<(), Error> {
        session.verify_owner()?;
        if key(session.custody_source()?)? != key(&open(&self.shared.site.sessions)?)? {
            return Err(Error::Stale);
        }
        self.verify_head(session)?;
        self.verify_queue(session)
    }
    fn verify_head(&self, session: &Session) -> Result<(), Error> {
        let head = &self.shared.job.base;
        let dir = SessionDirectory::scan(&self.shared.site.sessions)?;
        let view = dir.prepare_resume(&dir.summary(&head.binding.session)?)?;
        if session.binding() != &head.binding
            || !view.snapshot().since_checkpoint(&head.history)?.is_empty()
        {
            return Err(Error::Stale);
        }
        Ok(())
    }

    fn verify_queue(&self, session: &mut Session) -> Result<(), Error> {
        let head = &self.shared.job.base;
        if let Some(mark) = &head.inputs {
            if session.inputs()?.checkpoint() != *mark {
                return Err(Error::Stale);
            }
        } else {
            let dir = SessionDirectory::scan(&self.shared.site.sessions)?;
            dir.prepare_resume(&dir.summary(&head.binding.session)?)?
                .require_absent_queue()?;
        }
        Ok(())
    }

    pub async fn handle(
        self,
        run: &mut Run<'_>,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.shared
            .access(Right::Admit)
            .map_err(|_| Failure::Policy)?;
        if self.gate.scope()? != Scope::Execute {
            return Err(Failure::Policy);
        }
        self.verify_writer(run.session)
            .map_err(|_| Failure::Storage)?;
        run.with_duty(call, cancel, Some(&self)).await
    }

    pub(super) fn matches(
        &self,
        call: &str,
        summary: &str,
        version: &str,
        impact: Option<&Impact>,
    ) -> bool {
        let registered = self.registered;
        call == registered.job.call
            && summary == registered.summary
            && version == registered.version
            && impact == Some(&registered.impact)
    }

    pub(super) fn retain(&self, session: &mut Session) -> Result<(), Failure> {
        let item = session.take_execution().map_err(|_| Failure::Unresolved)?;
        *self
            .shared
            .original
            .lock()
            .map_err(|_| Failure::Unresolved)? = Some(item);
        self.shared
            .push(Step::Reserved, None)
            .map_err(|_| Failure::Unresolved)
    }

    pub(super) fn dispatch(
        &self,
        session: &mut Session,
        cancel: &Cancellation,
    ) -> Result<(), Failure> {
        self.shared
            .access(Right::Admit)
            .map_err(|_| Failure::Unresolved)?;
        self.shared
            .access(Right::Record)
            .map_err(|_| Failure::Unresolved)?;
        self.verify_queue(session)
            .map_err(|_| Failure::Unresolved)?;
        let mut state = self.shared.state.lock().map_err(|_| Failure::Unresolved)?;
        if state.steps.as_slice() != [Step::Reserved] {
            return Err(Failure::Unresolved);
        }
        self.gate
            .dispatch(cancel, || {
                state.steps.push(Step::Dispatched);
                Ok(())
            })
            .map_err(|_| Failure::Unresolved)?;
        self.shared
            .persist(&mut state)
            .map_err(|_| Failure::Unresolved)
    }

    pub(super) fn online(&self, failed: bool) -> Result<(), Failure> {
        let state = self.shared.state.lock().map_err(|_| Failure::Unresolved)?;
        match state.steps.as_slice() {
            [.., Step::Finished(d), Step::Cleaned] if (*d == Disposition::Succeeded) != failed => {
                Ok(())
            }
            _ => Err(Failure::Unresolved),
        }
    }
}

impl Recorder<'_> {
    fn verify(&self) -> Result<(), Error> {
        self.0.access(Right::Record)?;
        if key(&self.1)? != key(&open(&self.0.site.owner)?)? {
            return Err(Error::Denied);
        }
        Ok(())
    }

    pub fn facts(&self) -> Result<Vec<Fact>, Error> {
        self.verify()?;
        let state = self.0.state.lock().map_err(|_| Error::State)?;
        if state.steps.is_empty() {
            return Err(Error::State);
        }
        Ok(state.steps.iter().copied().map(Fact::from).collect())
    }

    pub fn not_delivered(&self) -> Result<(), Error> {
        self.verify()?;
        let marker = open(
            &self
                .0
                .site
                .sessions
                .join(format!("{}.lock", self.0.job.base.binding.session)),
        )?;
        marker.try_lock().map_err(|_| Error::Busy)?;
        self.0.push(
            Step::Finished(Disposition::NotStarted),
            Some(Step::Reserved),
        )
    }

    pub fn rejected(&self) -> Result<(), Error> {
        self.verify()?;
        self.0.push(
            Step::Finished(Disposition::NotStarted),
            Some(Step::Dispatched),
        )
    }

    fn record(&self, step: Step) -> Result<(), Error> {
        self.verify()?;
        if step == Step::Finished(Disposition::NotStarted) {
            return Err(Error::Invalid);
        }
        self.0.push(step, None)
    }

    pub fn started(&self) -> Result<(), Error> {
        self.record(Step::Started)
    }
    pub fn finished(&self, outcome: Disposition) -> Result<(), Error> {
        self.record(Step::Finished(outcome))
    }
    pub fn cleaned(&self) -> Result<(), Error> {
        self.record(Step::Cleaned)
    }
}
