use super::*;
use crate::harnesswork::{
    Event, View,
    attempts::{Finding, Progress, Verdict},
    lifecycle::{Action as Control, Phase},
};

impl Series {
    pub(super) fn confirm<R: Policy>(
        &self,
        ledger: &Ledger,
        src: &Evidence<R>,
        action: &Action,
    ) -> Result<Arc<Approval>, Error> {
        let now = self.current();
        // 重查全部历史，不能用最近的通过掩盖更早的缺证。
        for c in &self.log {
            if let Some(Action::Record(t)) = c.action.as_deref() {
                ledger.verify_reports(t, src).map_err(Error::Work)?;
            }
        }
        let prior = now.previous.as_ref();
        let feedback = prior.and_then(|p| p.feedback.as_ref());
        if feedback.is_some() {
            let route = match action {
                Action::Edit(Change::Prepare { route, .. }) => Some(route),
                Action::Assign { input, .. } => Some(&input.current),
                _ => None,
            };
            if let Some(route) = route {
                let original = prior
                    .and_then(|p| self.log.get(p.assigned.sequence() as usize))
                    .and_then(|c| c.snapshot.assignment.as_ref())
                    .ok_or(Error::Unverified)?;
                if original.current.context == route.context {
                    return Err(Error::Changed);
                }
            }
        }
        let a = src
            .reader()
            .confirm(now, action)
            .map_err(|e| Error::Work(WorkError::Evidence(e)))?;
        if !id(&a.id)
            || a.basis != now.snapshot.version
            || a.action != *action
            || a.previous.as_ref() != prior.map(|p| &p.terminal)
            || a.feedback.as_ref() != feedback
        {
            return Err(Error::Changed);
        }
        Ok(Arc::new(a.clone()))
    }
    pub(super) fn record<R: Policy>(
        &self,
        t: &Receipt,
        ledger: &Ledger,
        src: &Evidence<R>,
    ) -> Result<Previous, Error> {
        let pending = self.current().pending.as_ref().ok_or(Error::Phase)?;
        let start = pending.started.as_ref().ok_or(Error::Phase)?;
        if !Arc::ptr_eq(&t.owner, &self.ledger) || t.work() != pending.admission.work() {
            return Err(Error::Foreign);
        }
        let entries = ledger.history(t.work()).map_err(Error::Work)?;
        if entries.first().map(|e| e.receipt()) != Some(&pending.admission)
            || entries.get(1).map(|e| e.receipt()) != Some(start)
        {
            return Err(Error::Unverified);
        }
        if entries.last().map(|e| e.receipt()) != Some(t) {
            return Err(Error::Stale);
        }
        let view = View::replay(t, entries).map_err(Error::Work)?;
        let Phase::Terminal(outcome) = view.lifecycle().phase else {
            return Err(Error::Phase);
        };
        ledger.verify_reports(t, src).map_err(Error::Work)?;
        let cancelled = entries.iter().any(
            |e| matches!(e.event(), Event::Controlled(r) if r.command.action == Control::Cancel),
        );
        let feedback = match view.progress() {
            Progress::Observed(
                r,
                Finding::Failed(_)
                | Finding::Checked {
                    verdict: Verdict::Rejected,
                    ..
                },
            ) if outcome == Outcome::Failed && !cancelled => Some(r.clone()),
            _ => None,
        };
        Ok(Previous {
            assigned: pending.assigned.clone(),
            revision: view.admission().revision,
            terminal: t.clone(),
            outcome,
            feedback,
        })
    }
}
