//! One trusted local host, one immutable plan, one original execution service.
//! The host must authenticate subjects, serialize authorization changes and hold
//! its independent root leases. Never pass these handles or paths to products.
mod admission;
mod files;
mod settlement;
mod store;
#[cfg(test)]
mod tests;

use super::{
    Disposition, Error, ResumeSelection, Session, SessionDirectory,
    continuation::Head,
    execution_audit::{self, Fact, Observation, SessionRecord, Status, Trail},
    governance::{
        approval::Impact,
        control::{ExecutionGate, Scope},
    },
};
pub(super) use settlement::{Close, Tracking};
pub use settlement::{Executor, Observer, Report};
use std::{
    fs::File,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, Weak},
};
use store::{Phase, Record, Store};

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

struct Shared {
    site: Site,
    job: Job,
    access: Box<dyn Fn(Right) -> bool + Send + Sync>,
    store: Mutex<Store>,
}

/// Keep the original host registration and the returned handles private.
pub struct Custody(Arc<Shared>);
/// Consumed by handle. Dropping it cannot authorize a later delivery.
pub struct Admission<'a> {
    shared: Arc<Shared>,
    gate: &'a ExecutionGate,
    registered: &'a Proposal,
}
/// Only the authenticated execution service may record independent facts.
pub struct Recorder<'a>(&'a Shared, File);

impl Custody {
    /// Reserve before asking. The proposal comes from independent trusted storage.
    pub fn reserve<'a>(
        site: Site,
        proposal: &'a Proposal,
        gate: &'a ExecutionGate,
        access: impl Fn(Right) -> bool + Send + Sync + 'static,
    ) -> Result<(Self, Admission<'a>), Error> {
        if !access(Right::Admit) || !access(Right::Record) || gate.scope() != Ok(Scope::Execute) {
            return Err(Error::Denied);
        }
        let book = Self::connect(site, proposal.job.clone(), Box::new(access), true)?;
        let permit = Admission {
            shared: book.0.clone(),
            gate,
            registered: proposal,
        };
        Ok((book, permit))
    }

    /// Reopen only the original reservation. Never returns a fresh admission.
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
        job.validate()?;
        let store = Mutex::new(Store::connect(&site, &job, fresh)?);
        Ok(Self(Arc::new(Shared {
            site,
            job,
            access,
            store,
        })))
    }

    pub fn recorder(&self, owner: File) -> Result<Recorder<'_>, Error> {
        self.service(Right::Record, owner, Recorder)
    }

    fn service<'a, T>(
        &'a self,
        right: Right,
        owner: File,
        make: impl FnOnce(&'a Shared, File) -> T,
    ) -> Result<T, Error> {
        drop(self.0.authorize(right, Some(&owner))?);
        Ok(make(&self.0, owner))
    }
}

impl Job {
    fn validate(&self) -> Result<(), Error> {
        super::storage::validate(&self.base.binding)?;
        let ids = [&self.base.source, &self.executor, &self.plan, &self.id];
        if self.base.writer == 0
            || !ids.into_iter().all(|s| super::valid_id(s))
            || self.call.len() != 129
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}

impl Shared {
    fn lock(&self) -> Result<MutexGuard<'_, Store>, Error> {
        let store = self.store.lock().map_err(|_| Error::State)?;
        store.verify(&self.site, &self.job)?;
        Ok(store)
    }

    fn require(&self, right: Right) -> Result<(), Error> {
        if !(self.access)(right) {
            return Err(Error::Denied);
        }
        Ok(())
    }

    fn authorize(
        &self,
        right: Right,
        owner: Option<&File>,
    ) -> Result<MutexGuard<'_, Store>, Error> {
        self.require(right)?;
        if let Some(file) = owner
            && files::identity(file)? != self.site.owner_id()?
        {
            return Err(Error::Denied);
        }
        self.lock()
    }

    fn select<'a>(&self, dir: &'a SessionDirectory) -> Result<ResumeSelection<'a>, Error> {
        let base = &self.job.base;
        let selection = dir.prepare_resume(&dir.summary(&base.binding.session)?)?;
        selection.snapshot().since_checkpoint(&base.history)?;
        match &base.inputs {
            Some(mark) if selection.preview_inputs(mark)?.checkpoint() != *mark => {
                return Err(Error::Stale);
            }
            None => selection.require_absent_queue()?,
            _ => {}
        }
        Ok(selection)
    }

    fn read(&self, record: &Record) -> Result<Report, Error> {
        let dir = SessionDirectory::scan(&self.site.sessions)?;
        let selection = self.select(&dir)?;
        self.report(record, selection.snapshot())
    }
}

impl Recorder<'_> {
    fn authorized(&self) -> Result<MutexGuard<'_, Store>, Error> {
        self.0.authorize(Right::Record, Some(&self.1))
    }

    pub fn facts(&self) -> Result<Vec<Fact>, Error> {
        let store = self.authorized()?;
        let record = store.load()?;
        self.0.read(&record)?;
        self.0.require(Right::Record)?;
        record.claim.phase.facts()
    }

    fn update(&self, step: impl FnOnce(Phase) -> Result<Phase, Error>) -> Result<(), Error> {
        let store = self.authorized()?;
        let mut record = store.load()?;
        self.0.read(&record)?;
        let next = step(record.claim.phase)?;
        self.0.require(Right::Record)?;
        store.change(&mut record, next)
    }

    /// Require separate non-delivery evidence and fencing of the former writer.
    pub fn not_delivered(&self) -> Result<(), Error> {
        drop(self.authorized()?);
        let marker = self.0.site.marker(&self.0.job.base.binding.session)?;
        files::lock(&marker)?;
        let outcome = self.update(|phase| match phase {
            Phase::Reserved => Ok(Phase::End {
                sent: false,
                outcome: Disposition::NotStarted,
                cleaned: false,
            }),
            _ => Err(Error::State),
        });
        marker.unlock().map_err(|_| Error::Io)?;
        outcome
    }

    /// The original service explicitly rejected a delivered request before start.
    pub fn rejected(&self) -> Result<(), Error> {
        self.update(|phase| match phase {
            Phase::Dispatched => Ok(Phase::End {
                sent: true,
                outcome: Disposition::NotStarted,
                cleaned: false,
            }),
            _ => Err(Error::State),
        })
    }

    pub fn started(&self) -> Result<(), Error> {
        self.update(|phase| match phase {
            Phase::Dispatched => Ok(Phase::Started),
            _ => Err(Error::State),
        })
    }

    /// Record proven termination only. This does not imply cleanup.
    pub fn finished(&self, outcome: Disposition) -> Result<(), Error> {
        self.update(|phase| match phase {
            _ if outcome == Disposition::NotStarted => Err(Error::Invalid),
            Phase::Started => Ok(Phase::End {
                sent: true,
                outcome,
                cleaned: false,
            }),
            _ => Err(Error::State),
        })
    }

    /// Confirm that all preparation and execution resources have been accounted for.
    pub fn cleaned(&self) -> Result<(), Error> {
        self.update(|phase| match phase {
            Phase::End {
                sent,
                outcome,
                cleaned: false,
            } => Ok(Phase::End {
                sent,
                outcome,
                cleaned: true,
            }),
            _ => Err(Error::State),
        })
    }
}
