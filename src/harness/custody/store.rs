//! A claim is created only by moving the live Execution into deposit().
//! Never re-create Execution or Confirmation on replay.
use super::{
    Error, Job, Site,
    files::{self, Identity, Journal},
};
use crate::harness::{
    Disposition, Execution, HistoryCheckpoint,
    execution_audit::{Fact, Order},
};
use serde::{Deserialize, Serialize};

type Digest = [u8; 32];

impl Job {
    fn digest(&self) -> Result<Digest, Error> {
        let b = &self.base;
        let queue = b
            .inputs
            .as_ref()
            .map(|i| (&i.identity, i.position, i.digest));
        files::digest((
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
    }

    pub(super) fn order(&self, approval: &HistoryCheckpoint) -> Order {
        Order {
            source: self.base.source.clone(),
            generation: self.base.writer,
            id: self.id.clone(),
            executor: self.executor.clone(),
            plan: self.plan.clone(),
            call: self.call.clone(),
            approval: approval.clone(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Claim {
    ticket: String,
    job: Digest,
    pub approval: HistoryCheckpoint,
    pub phase: Phase,
}

#[derive(Serialize, Deserialize, Copy, Clone, PartialEq, Eq)]
pub(super) enum Phase {
    Reserved,
    Crossing,
    Dispatched,
    Started,
    End {
        sent: bool,
        outcome: Disposition,
        cleaned: bool,
    },
}

impl Phase {
    pub fn facts(self) -> Result<Vec<Fact>, Error> {
        use Fact::*;
        let mut facts = vec![Reserved];
        match self {
            Self::Reserved => {}
            Self::Crossing => return Err(Error::Stale),
            Self::Dispatched => facts.push(Dispatched),
            Self::Started => facts.extend([Dispatched, Started]),
            Self::End {
                sent,
                outcome,
                cleaned,
            } => {
                if sent {
                    facts.push(Dispatched);
                }
                if outcome != Disposition::NotStarted {
                    facts.push(Started);
                }
                facts.push(Finished(outcome));
                if cleaned {
                    facts.push(Cleaned);
                }
            }
        }
        Ok(facts)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    origins: Vec<Identity>,
    job: Digest,
    duty: Option<Duty>,
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Duty {
    ticket: String,
    original: Digest,
    pub approval: HistoryCheckpoint,
    pub history: HistoryCheckpoint,
    pub receipt: Option<u64>,
}

pub(super) struct Record {
    pub duty: Duty,
    pub claim: Claim,
}

pub(super) struct Store {
    book: Journal,
    depot: Journal,
    origins: Vec<Identity>,
    job: Digest,
}

impl Store {
    pub fn connect(site: &Site, job: &Job, fresh: bool) -> Result<Self, Error> {
        site.validate()?;
        let store = Self {
            book: Journal::acquire(&site.registry, "book")?,
            depot: Journal::acquire(&site.depot, "claim")?,
            origins: site.origins(&job.base.binding.session)?,
            job: job.digest()?,
        };
        if fresh {
            store.reserve()?;
        } else {
            store.read()?;
        }
        Ok(store)
    }

    fn reserve(&self) -> Result<(), Error> {
        self.book.vacant()?;
        self.depot.vacant()?;
        self.save(None, true)
    }

    fn save(&self, duty: Option<Duty>, fresh: bool) -> Result<(), Error> {
        self.book.save(
            &Book {
                job: self.job,
                origins: self.origins.clone(),
                duty,
            },
            fresh,
        )?;
        Ok(())
    }

    fn read(&self) -> Result<Option<Record>, Error> {
        let (book, _) = self.book.read::<Book>()?;
        if book.origins != self.origins || book.job != self.job {
            return Err(Error::Stale);
        }
        // Before handoff both sides are empty. A claim without its matching
        // registration is a conflict on the live handle as well as on reopen.
        let Some(duty) = book.duty else {
            self.depot.vacant()?;
            return Ok(None);
        };
        self.original(duty).map(Some)
    }

    pub fn verify(&self, site: &Site, job: &Job) -> Result<(), Error> {
        if self.origins != site.origins(&job.base.binding.session)? {
            return Err(Error::Stale);
        }
        Ok(())
    }

    pub fn empty(&self) -> Result<(), Error> {
        self.read()?.is_none().then_some(()).ok_or(Error::Conflict)
    }

    pub fn deposit(
        &self,
        execution: Execution,
        job: &Job,
        approval: HistoryCheckpoint,
    ) -> Result<(), Error> {
        self.empty()?;
        if execution.call() != job.call || execution.decision() != approval.revision() {
            return Err(Error::Stale);
        }
        let claim = Claim {
            job: self.job,
            ticket: crate::harness::identity::allocate()?.to_string(),
            approval: approval.clone(),
            phase: Phase::Reserved,
        };
        let original = self.depot.save(&claim, true)?;
        let duty = Duty {
            original,
            ticket: claim.ticket,
            history: approval.clone(),
            approval,
            receipt: None,
        };
        self.advance(duty)
    }

    pub fn load(&self) -> Result<Record, Error> {
        self.read()?.ok_or(Error::State)
    }

    fn original(&self, duty: Duty) -> Result<Record, Error> {
        let (claim, digest) = self.depot.read::<Claim>()?;
        if digest != duty.original
            || claim.ticket != duty.ticket
            || claim.job != self.job
            || claim.approval != duty.approval
        {
            return Err(Error::Stale);
        }
        Ok(Record { duty, claim })
    }

    pub fn change(&self, record: &mut Record, phase: Phase) -> Result<(), Error> {
        record.claim.phase = phase;
        self.publish(record)
    }

    pub fn publish(&self, record: &mut Record) -> Result<(), Error> {
        record.duty.original = self.depot.save(&record.claim, false)?;
        self.advance(record.duty.clone())
    }

    pub fn interrupted(&self, duty: &mut Duty, head: HistoryCheckpoint) -> Result<(), Error> {
        if duty.history != head {
            duty.history = head;
            self.advance(duty.clone())?;
        }
        Ok(())
    }

    pub fn advance(&self, duty: Duty) -> Result<(), Error> {
        self.save(Some(duty), false)
    }
}
