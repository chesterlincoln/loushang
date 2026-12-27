use super::*;
use crate::{
    agent::Failure,
    ai::{Cancellation, ToolCall},
    harness::{
        Action, continuation,
        governance::{Outcome, Run},
    },
};

impl Admission<'_> {
    fn writer(&self, session: &mut Session) -> Result<(), Error> {
        let shared = &self.shared;
        let base = &shared.job.base;
        let bound = files::open(&shared.site.sessions, true)?;
        session.custody_writer(&bound)?;
        if session.binding() != &base.binding {
            return Err(Error::Binding);
        }
        session.verify_queue_head(base.inputs.as_ref())
    }

    fn ready(&self, session: &mut Session) -> Result<(), Error> {
        self.writer(session)?;
        let shared = &self.shared;
        shared.lock()?.empty()?;
        self.unused(session)
    }

    fn unused(&self, session: &Session) -> Result<(), Error> {
        let shared = &self.shared;
        let entries = session.since(0)?;
        if entries.iter().any(|entry| entry.op == shared.job.id) {
            return Err(Error::Conflict);
        }
        if continuation::validate(entries, session.managed_from())? > shared.job.base.writer
            || session.custody_head()? != shared.job.base.history
        {
            return Err(Error::Stale);
        }
        Ok(())
    }

    /// Consume this one reservation. Failure after approval can mean an unknown effect.
    pub async fn handle(
        self,
        run: &mut Run<'_>,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.shared
            .require(Right::Admit)
            .map_err(|_| Failure::Policy)?;
        if self.gate.scope()? != Scope::Execute {
            return Err(Failure::Policy);
        }
        self.ready(run.session).map_err(|_| Failure::Storage)?;
        run.with_duty(call, cancel, Some(&self)).await
    }

    pub(in crate::harness) fn matches(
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

    pub(in crate::harness) fn retain(&self, session: &mut Session) -> Result<(), Failure> {
        self.deposit(session).map_err(|_| Failure::Unresolved)
    }

    fn deposit(&self, session: &mut Session) -> Result<(), Error> {
        session.track(Tracking::new(&self.shared));
        let execution = session.take_execution()?;
        self.writer(session)?;
        let approval = session.custody_head()?;
        let job = &self.shared.job;
        let changes = session.since(job.base.history.revision())?;
        if !matches!(changes,[p,d] if matches!(&p.action,Action::Propose{call,..} if call==&job.call)
            && matches!(d.action,Action::Decide{approve:true,..}))
        {
            return Err(Error::Stale);
        }
        self.shared.lock()?.deposit(execution, job, approval)
    }

    pub(in crate::harness) fn dispatch(
        &self,
        session: &mut Session,
        cancel: &Cancellation,
    ) -> Result<(), Failure> {
        self.deliver(session, cancel)
            .map_err(|_| Failure::Unresolved)
    }

    fn deliver(&self, session: &mut Session, cancel: &Cancellation) -> Result<(), Error> {
        self.writer(session)?;
        let shared = &self.shared;
        let store = shared.authorize(Right::Admit, None)?;
        shared.require(Right::Record)?;
        let mut record = store.load()?;
        if shared.read(&record)?.execution.executor != Status::Reserved {
            return Err(Error::State);
        }
        store.change(&mut record, Phase::Crossing)?;
        self.cross(&store, &mut record, cancel)
    }

    fn cross(
        &self,
        store: &Store,
        record: &mut Record,
        cancel: &Cancellation,
    ) -> Result<(), Error> {
        self.shared.require(Right::Admit)?;
        self.shared.require(Right::Record)?;
        // Only the original, synchronous delivery knows it did not run the closure.
        // An interrupted caller can never roll this back on the strength of an old lock.
        let result = self.gate.dispatch(cancel, || {
            record.claim.phase = Phase::Dispatched;
            Ok(())
        });
        if result.is_err() {
            store.change(record, Phase::Reserved)?;
            return Err(Error::Denied);
        }
        #[cfg(test)]
        if super::tests::fault(Some("after-dispatch")) {
            return Err(Error::Io);
        }
        store.publish(record)
    }
}
