//! D53 sandbox. Never linked into the shipping SDK.
use super::{
    Action, Binding, Disposition, Error, HistoryCheckpoint, Session, SessionDirectory,
    SessionSnapshot,
};
use crate::harness::execution_audit::{
    self, Fact, Observation, Order, SessionRecord, Status, Trail,
};
use serde::{Deserialize, Serialize};
use std::{fs::File, path::Path};
use store::{Identity, Root, identity};

pub mod lab;
mod store;

// Values other than request ID and approval are fixed by this one-job fixture.
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Intent {
    id: String,
    approval: HistoryCheckpoint,
}

impl Intent {
    fn order(&self) -> Order {
        Order {
            id: self.id.clone(),
            source: "source-1".into(),
            generation: 9,
            executor: "depot-1".into(),
            plan: "archive-7-v1".into(),
            call: "archive.7".into(),
            approval: self.approval.clone(),
        }
    }
}

#[derive(PartialEq, Eq, Serialize, Deserialize, Copy, Clone)]
enum Stage {
    Reserved,
    Fence,
    Started,
    Finished {
        sent: bool,
        outcome: Disposition,
        cleaned: bool,
    },
}

impl Stage {
    fn facts(self) -> Vec<Fact> {
        use Fact::*;
        match self {
            Self::Reserved => vec![Reserved],
            Self::Fence => vec![Reserved, Dispatched],
            Self::Started => vec![Reserved, Dispatched, Started],
            Self::Finished {
                sent,
                outcome,
                cleaned,
            } => {
                let mut facts = vec![Reserved];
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
                facts
            }
        }
    }
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Deposit {
    nonce: String,
    intent: Intent,
    stage: Stage,
}

impl Deposit {
    fn digest(&self) -> Result<[u8; 32], Error> {
        use sha2::{Digest, Sha256};
        let data = serde_json::to_vec(self).map_err(|_| Error::Invalid)?;
        Ok(Sha256::digest(data).into())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Registry {
    format: u8,
    origins: [Identity; 6],
    expected: Intent,
    original: Identity,
    digest: [u8; 32],
    history: HistoryCheckpoint,
    route: lab::Route,
    dispatch: bool,
    read: bool,
    maintenance: bool,
    receipt: Option<u64>,
}

impl Registry {
    fn authorize(&self, owner: &File) -> Result<(), Error> {
        if !self.maintenance || identity(owner, false)? != self.origins[5] {
            return Err(Error::Denied);
        }
        Ok(())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub execution: Observation,
    pub receipt: Option<u64>,
}

pub struct Observer<'a>(&'a Root);
pub struct Executor<'a>(&'a Root, File);

impl Root {
    fn registry(&self) -> Result<Registry, Error> {
        let book: Registry = self.load("book")?;
        if book.format != 1 {
            return Err(Error::Version);
        }
        Ok(book)
    }

    fn snapshot(&self) -> Result<SessionSnapshot, Error> {
        let dir = self.sessions()?;
        let item = dir.summary("box")?;
        dir.preview(&item)
    }

    fn publish(&self, book: &mut Registry) -> Result<(), Error> {
        let view = self.snapshot()?;
        book.history = view.history_checkpoint(view.revision())?;
        self.save("book", book)
    }

    fn deposit(&self, book: &Registry) -> Result<Deposit, Error> {
        let original: Deposit = self.load("depot/claim")?;
        if self.claim()? != book.original || original.digest()? != book.digest {
            return Err(Error::Stale);
        }
        Ok(original)
    }

    fn check(&self, book: &Registry, id: &str) -> Result<Report, Error> {
        if book.expected.id != id || book.origins != self.origins()? {
            return Err(Error::Stale);
        }
        let original = self.deposit(book)?;
        let view = self.snapshot()?;
        if !view.since_checkpoint(&book.history)?.is_empty() {
            return Err(Error::Stale);
        }
        let facts = original.stage.facts();
        let trail = Trail {
            order: &original.intent.order(),
            facts: &facts,
        };
        let execution = execution_audit::inspect(&view, &book.expected.order(), Some(trail))?;
        book.report(&view, execution)
    }
}

impl Registry {
    fn report(&self, view: &SessionSnapshot, execution: Observation) -> Result<Report, Error> {
        let receipt = self.receipt;
        let recorded = matches!(
            execution.session,
            SessionRecord::Settled(_) | SessionRecord::Online { .. }
        );
        if recorded != receipt.is_some() {
            return Err(Error::Conflict);
        }
        if let Some(n) = receipt
            && (view.find(&self.expected.id).map(|e| e.sequence) != Some(n)
                || n != view.revision()
                || !matches!(execution.executor, Status::ConfirmedCleanup(_)))
        {
            return Err(Error::Conflict);
        }
        Ok(Report { execution, receipt })
    }
}

impl Root {
    fn resume(&self, book: &Registry) -> Result<Session, Error> {
        let dir = self.sessions()?;
        let selected = dir.prepare_resume(&dir.summary("box")?)?;
        if !selected
            .snapshot()
            .since_checkpoint(&book.history)?
            .is_empty()
        {
            return Err(Error::Stale);
        }
        selected.require_absent_queue()?;
        selected.resume()
    }
}

impl Observer<'_> {
    pub fn lookup(&self, id: &str) -> Result<Report, Error> {
        let book = self.0.registry()?;
        if !book.read {
            return Err(Error::Denied);
        }
        self.0.check(&book, id)
    }
}

impl Executor<'_> {
    pub fn settle(&self, id: &str) -> Result<u64, Error> {
        let mut book = self.0.registry()?;
        book.authorize(&self.1)?;
        let report = self.0.check(&book, id)?;
        if let Some(position) = report.receipt {
            return Ok(position);
        }
        let Status::ConfirmedCleanup(outcome) = report.execution.executor else {
            return Err(Error::State);
        };
        let job = book.expected.order();
        let mut session = self.0.resume(&book)?;
        // Only this private Fake simulates the durable equivalent of reconcile.
        // No Execution/Confirmation is re-created or returned to callers.
        session.verify_owner()?;
        let receipt = session.append(
            id,
            Action::Settled {
                decision: job.approval.revision(),
                call: job.call,
                outcome,
            },
        )?;
        book.receipt = Some(receipt.sequence);
        self.0.publish(&mut book)?;
        Ok(receipt.sequence)
    }
}
