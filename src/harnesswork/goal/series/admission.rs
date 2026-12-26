use super::*;
use crate::harnesswork::lifecycle::{Action as Control, Change as Transition};

impl Series {
    pub(super) fn validate_assignment(
        &self,
        input: &Assignment,
        start: &Command,
        ledger: &Ledger,
    ) -> Result<(), Error> {
        if self.current().snapshot.reviewer.is_none() || self.current().snapshot.outcome.is_some() {
            return Err(Error::Phase);
        }
        if ![
            &input.operation,
            &input.work.id,
            &input.work.scope.product,
            &input.work.scope.workspace,
            &input.binding,
            &input.batch,
        ]
        .into_iter()
        .all(|v| id(v))
        {
            return Err(Error::Invalid);
        }
        if input.work.scope != *self.goal.scope() {
            return Err(Error::Foreign);
        }
        self.current().snapshot.route(&input.current)?;
        check_start(start, ledger)?;
        if input.operation == start.operation {
            return Err(Error::Conflict);
        }
        if !matches!(&input.current.tasks[..], [x, y] if x.step.role != y.step.role) {
            return Err(Error::Phase);
        }
        Ok(())
    }

    pub(super) fn recover<R: Policy>(
        &self,
        next: &mut Checkpoint,
        start: &Command,
        ledger: &mut Ledger,
        src: &Evidence<R>,
    ) -> Result<(), Error> {
        let pending = next
            .pending
            .as_mut()
            .filter(|p| p.started.is_none())
            .ok_or(Error::Phase)?;
        check_start(start, ledger)?;
        let assignment = self
            .log
            .get(pending.assigned.sequence() as usize)
            .ok_or(Error::Unverified)?;
        let spec = assignment
            .snapshot
            .assignment
            .as_ref()
            .ok_or(Error::Unverified)?;
        if pending.assigned != assignment.snapshot.version
            || assignment.snapshot.outcome.as_ref()
                != Some(&Disposition::Admitted(pending.admission.clone()))
            || ledger.find(&spec.operation).as_ref() != Some(&pending.admission)
            || pending.admission.sequence() != 0
            || ledger
                .history(&spec.work)
                .map_err(Error::Work)?
                .last()
                .map(|e| e.receipt())
                != Some(&pending.admission)
        {
            return Err(Error::Unverified);
        }
        let r = activate(&pending.admission, start, ledger, src).map_err(Error::Work)?;
        pending.started = Some(r);
        pending.issue = None;
        Ok(())
    }
}

fn check_start(c: &Command, ledger: &Ledger) -> Result<(), Error> {
    if c.action != Control::Start || !id(&c.actor) || !id(&c.operation) {
        return Err(Error::Invalid);
    }
    if ledger.find(&c.operation).is_some() {
        return Err(Error::Conflict);
    }
    Ok(())
}
pub(super) fn activate<R: Policy>(
    admission: &Receipt,
    c: &Command,
    ledger: &mut Ledger,
    src: &Evidence<R>,
) -> Result<Receipt, WorkError> {
    match ledger.control(admission, c.clone(), src)? {
        Transition::Applied(r) => Ok(r),
        Transition::Recovered(_) => Err(WorkError::Conflict),
    }
}
