use super::*;
use crate::harness::{Action, SessionSnapshot, governance::Outcome};

#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub execution: Observation,
    pub receipt: Option<u64>,
}

/// An authorized projection, never a retry or a signing grant.
pub struct Observer<'a>(&'a Shared);
/// Restricted to the authenticated original execution service.
pub struct Executor<'a>(&'a Shared, File);

impl Custody {
    pub fn observer(&self) -> Observer<'_> {
        Observer(&self.0)
    }
    pub fn executor(&self, owner: File) -> Result<Executor<'_>, Error> {
        self.service(Right::Settle, owner, Executor)
    }
}

impl Shared {
    fn original(&self, id: &str) -> Result<(), Error> {
        if self.job.id != id {
            return Err(Error::Stale);
        }
        Ok(())
    }

    pub(super) fn report(&self, record: &Record, view: &SessionSnapshot) -> Result<Report, Error> {
        let duty = &record.duty;
        if !view.since_checkpoint(&duty.history)?.is_empty() {
            return Err(Error::Stale);
        }
        let facts = record.claim.phase.facts()?;
        let expected = self.job.order(&duty.approval);
        let trail = Trail {
            order: &self.job.order(&record.claim.approval),
            facts: &facts,
        };
        let execution = execution_audit::inspect(view, &expected, Some(trail))?;
        let report = Report {
            execution,
            receipt: duty.receipt,
        };
        report.verify(view, &self.job.id)?;
        Ok(report)
    }
}

impl Report {
    fn verify(&self, view: &SessionSnapshot, id: &str) -> Result<(), Error> {
        let final_entry = matches!(
            self.execution.session,
            SessionRecord::Online { .. } | SessionRecord::Settled(_)
        );
        if final_entry != self.receipt.is_some()
            || view.find(id).map(|e| e.sequence) != self.receipt
        {
            return Err(Error::Conflict);
        }
        if let Some(seq) = self.receipt {
            self.cleaned()?;
            if seq != view.revision() {
                return Err(Error::Stale);
            }
        }
        Ok(())
    }
    fn cleaned(&self) -> Result<Disposition, Error> {
        match self.execution.executor {
            Status::ConfirmedCleanup(d) => Ok(d),
            _ => Err(Error::State),
        }
    }
}

impl Observer<'_> {
    pub fn lookup(&self, id: &str) -> Result<Report, Error> {
        let store = self.0.authorize(Right::Read, None)?;
        self.0.original(id)?;
        let report = self.0.read(&store.load()?)?;
        self.0.require(Right::Read)?;
        Ok(report)
    }
}

// Only a validated transaction can request a terminal write. Session still
// owns transition checks, local persistence and operation idempotence.
pub(in crate::harness) struct Close<'a>(
    pub(in crate::harness) &'a str,
    pub(in crate::harness) Action,
    (),
);
impl Shared {
    fn close(
        &self,
        session: &mut Session,
        store: &Store,
        mut record: Record,
        action: Action,
    ) -> Result<u64, Error> {
        let receipt = session.close_custody(Close(&self.job.id, action, ()))?;
        if !receipt.fresh {
            return Err(Error::Conflict);
        }
        record.duty.history = session.custody_head()?;
        record.duty.receipt = Some(receipt.sequence);
        self.read(&record)?;
        store.advance(record.duty)?;
        Ok(receipt.sequence)
    }
}

impl Admission<'_> {
    pub(in crate::harness) fn online(
        &self,
        session: &mut Session,
        out: &Outcome,
    ) -> Result<u64, Error> {
        let shared = &self.shared;
        let store = shared.authorize(Right::Record, None)?;
        let record = store.load()?;
        let outcome = shared.read(&record)?.cleaned()?;
        if (outcome == Disposition::Succeeded) == out.failed {
            return Err(Error::Conflict);
        }
        shared.require(Right::Record)?;
        shared.close(
            session,
            &store,
            record,
            Action::Result {
                call: shared.job.call.clone(),
                content: out.content.clone(),
                failed: out.failed,
            },
        )
    }
}

impl Executor<'_> {
    /// Confirm only this original job. After lost acknowledgement retry the same ID.
    pub fn settle(&self, id: &str) -> Result<u64, Error> {
        let shared = self.0;
        let store = shared.authorize(Right::Settle, Some(&self.1))?;
        shared.original(id)?;
        let record = store.load()?;
        let dir = SessionDirectory::scan(&shared.site.sessions)?;
        let selection = shared.select(&dir)?;
        let report = shared.report(&record, selection.snapshot())?;
        shared.require(Right::Settle)?;
        if let Some(seq) = report.receipt {
            return Ok(seq);
        }
        self.finish(&store, record, selection, report)
    }

    fn finish(
        &self,
        store: &Store,
        mut record: Record,
        selection: ResumeSelection<'_>,
        report: Report,
    ) -> Result<u64, Error> {
        let outcome = report.cleaned()?;
        let job = &self.0.job;
        let mut writer = match &job.base.inputs {
            Some(mark) => selection.resume_at_inputs(mark)?,
            None => selection.resume()?,
        };
        // resume may have synchronously interrupted a previously active job.
        store.interrupted(&mut record.duty, writer.custody_head()?)?;
        self.0.require(Right::Settle)?;
        let decision = record.duty.approval.revision();
        let action = Action::Settled {
            decision,
            call: job.call.clone(),
            outcome,
        };
        self.0.close(&mut writer, store, record, action)
    }
}

/// The original writer can advance independent progress only on its own
/// acknowledged interruption or note. No reattachment from visible history.
pub(in crate::harness) struct Tracking(Weak<Shared>);
impl Tracking {
    pub(super) fn new(shared: &Arc<Shared>) -> Self {
        Self(Arc::downgrade(shared))
    }
    pub(in crate::harness) fn advance(&self, session: &Session) -> Result<(), Error> {
        let shared = self.0.upgrade().ok_or(Error::Stale)?;
        let store = shared.lock()?;
        let mut record = store.load()?;
        let head = session.custody_head()?;
        if record.duty.history.revision().checked_add(1) != Some(head.revision()) {
            return Err(Error::Stale);
        }
        record.duty.history = head;
        shared.read(&record)?;
        store.advance(record.duty)
    }
}
