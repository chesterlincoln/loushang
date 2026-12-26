use super::{History, Ledger, id};
use crate::harnesswork::{Entry, Error, Event, Receipt, attempts::*};
use std::sync::Arc;

const MAX_ATTEMPTS: usize = 128;

impl History {
    pub(super) fn actions(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        // 只写入已登记的位置，底层历史只追加。
        self.actions.iter().map(|&index| &self.entries[index])
    }
    pub(super) fn at(&self, receipt: &Receipt) -> Result<&Event, Error> {
        self.entries
            .get(receipt.sequence() as usize)
            .filter(|e| e.receipt() == receipt)
            .map(Entry::event)
            .ok_or(Error::Foreign)
    }
    fn finding(&self, r: &Report, reader: &impl Reader) -> Result<Finding, Error> {
        let Event::Attempted(a) = self.at(&r.attempt)? else {
            return Err(Error::Mismatch);
        };
        let Event::Linked(link) = self.at(&r.link)? else {
            return Err(Error::Mismatch);
        };
        if a.step != link.step || r.link.sequence() <= r.attempt.sequence() {
            return Err(Error::Mismatch);
        }
        let proof = reader.read(&link.source).map_err(Error::Evidence)?;
        if proof.source != link.source
            || proof.attempt != r.attempt
            || proof.actor != a.actor
            || proof.effect != a.effect
            || proof.subject != a.subject
        {
            return Err(Error::Mismatch);
        }
        match (&a.subject, &proof.finding) {
            (None, Finding::Produced(x)) if id(&x.id) && id(&x.version) => {}
            (Some(subject), Finding::Checked { artifact, .. }) => {
                let Event::Reported(_, Finding::Produced(original)) = self.at(subject)? else {
                    return Err(Error::Mismatch);
                };
                if artifact != original {
                    return Err(Error::Mismatch);
                }
            }
            (_, Finding::Failed(_) | Finding::Stopped { .. }) => {}
            _ => return Err(Error::Mismatch),
        }
        Ok(proof.finding)
    }
    pub(super) fn verify(&self, reader: &impl Reader) -> Result<(), Error> {
        for e in self.actions() {
            if let Event::Reported(report, finding) = e.event()
                && &self.finding(report, reader)? != finding
            {
                return Err(Error::Mismatch);
            }
        }
        Ok(())
    }
    fn reviewable(
        &self,
        subject: &Receipt,
        actor: &str,
        reader: &impl Reader,
    ) -> Result<(), Error> {
        if self.actions().any(
            |e| matches!(e.event(), Event::Attempted(a) if a.subject.is_none() && a.actor == actor),
        ) {
            return Err(Error::Participant);
        }
        let Event::Reported(_, Finding::Produced(artifact)) = self.at(subject)? else {
            return Err(Error::Mismatch);
        };
        for later in self
            .actions()
            .rev()
            .take_while(|e| e.receipt().sequence() > subject.sequence())
        {
            match later.event() {
                Event::Attempted(a) if a.subject.is_none() => return Err(Error::Phase),
                Event::Reported(_, Finding::Checked { .. }) => return Err(Error::Phase),
                _ => {}
            }
        }
        self.verify(reader)?;
        check_current(subject, artifact, reader)
    }
}
pub(super) fn check_current(
    receipt: &Receipt,
    artifact: &Artifact,
    reader: &impl Reader,
) -> Result<(), Error> {
    let now = reader.current(receipt.work()).map_err(Error::Evidence)?;
    if &now != artifact {
        return Err(Error::Outdated);
    }
    Ok(())
}
impl Ledger {
    pub(super) fn tracking<R>(
        &self,
        head: &Receipt,
        source: &Evidence<R>,
    ) -> Result<&History, Error> {
        if !Arc::ptr_eq(&self.owner, &head.owner) {
            return Err(Error::Foreign);
        }
        let h = self.works.get(&head.work.id).ok_or(Error::UnknownWork)?;
        if h.reader
            .as_ref()
            .is_some_and(|owner| !Arc::ptr_eq(owner, &source.identity))
        {
            return Err(Error::Foreign);
        }
        Ok(h)
    }
    pub(super) fn retry(
        &self,
        op: &str,
        head: &Receipt,
        width: u64,
        identical: impl FnOnce(&Event) -> bool,
    ) -> Result<Option<Receipt>, Error> {
        if !id(op) {
            return Err(Error::Invalid);
        }
        if let Some(old) = self.previous(op)? {
            if old.receipt().work() != head.work()
                || old.receipt().sequence() != head.sequence() + width
                || !identical(old.event())
            {
                return Err(Error::Conflict);
            }
            return Ok(Some(old.receipt().clone()));
        }
        if self.history(head.work())?.last().map(Entry::receipt) != Some(head) {
            return Err(Error::Stale);
        }
        Ok(None)
    }
    fn record(
        &mut self,
        head: &Receipt,
        op: &str,
        owner: &Arc<()>,
        event: Event,
    ) -> Result<Receipt, Error> {
        let h = self
            .works
            .get_mut(&head.work.id)
            .ok_or(Error::UnknownWork)?;
        let receipt = Receipt {
            sequence: head.sequence() + 1,
            ..head.clone()
        };
        if let Event::Attempted(a) = &event {
            self.effects.insert(a.effect.clone());
        }
        h.reader.get_or_insert_with(|| owner.clone());
        let entry = Entry {
            receipt: receipt.clone(),
            event,
        };
        h.control.observe(&entry);
        h.actions.push(h.entries.len());
        h.entries.push(entry);
        self.operations.insert(op.into(), receipt.clone());
        Ok(receipt)
    }
    /// 为已受理的双步骤工作登记意图。生产意图立即废止先前生产报告的检查资格。
    ///
    /// 账本不自动预留来源位置。唯一宿主须在此调用前预留本次所需的全局交接容量，
    /// 阻止普通交接挤占，启动前再核实权限和预留。每工作至多 128 次尝试。
    /// 精确重取只返回原意图，绝不能据此重新启动执行。受控工作还须通过 Dispatch。
    pub fn attempt<R: Reader>(
        &mut self,
        head: &Receipt,
        a: Attempt,
        src: &Evidence<R>,
    ) -> Result<Receipt, Error> {
        let h = self.tracking(head, src)?;
        if let Some(old) = self.retry(
            &a.operation,
            head,
            1,
            |e| matches!(e, Event::Attempted(x) if x == &a),
        )? {
            return Ok(old);
        }
        if !id(&a.actor) || !id(&a.effect) || !id(&a.step) {
            return Err(Error::Invalid);
        }
        h.allow_attempt()?;
        if self.effects.contains(&a.effect) {
            return Err(Error::Conflict);
        }
        if matches!(
            h.actions().next_back().map(Entry::event),
            Some(Event::Attempted(_))
        ) {
            return Err(Error::Phase);
        }
        if h.actions.len() >= 2 * MAX_ATTEMPTS {
            return Err(Error::Capacity);
        }
        let Some(Event::Accepted(admitted)) = h.entries.first().map(Entry::event) else {
            return Err(Error::History);
        };
        let [make, review] = admitted.steps.as_slice() else {
            return Err(Error::Phase);
        };
        if make.role == review.role {
            return Err(Error::Phase);
        }
        match (&a.subject, &a.step) {
            (None, s) if *s == make.id => {}
            (Some(subject), s) if *s == review.id => {
                h.reviewable(subject, &a.actor, src.reader())?
            }
            _ if !h.steps.contains(&a.step) => return Err(Error::UnknownStep),
            _ => return Err(Error::Phase),
        }
        self.record(
            head,
            &a.operation,
            &src.identity,
            Event::Attempted(a.clone()),
        )
    }
    /// 回查原凭据并记录已结算的操作。交错写入后用当前末尾，同时保留原意图与交接。
    /// 证据不能核实则保持 Pending。精确重试须传入原前驱，不重新读取材料。
    pub fn report<R: Reader>(
        &mut self,
        head: &Receipt,
        r: Report,
        src: &Evidence<R>,
    ) -> Result<Receipt, Error> {
        let h = self.tracking(head, src)?;
        if let Some(old) = self.retry(
            &r.operation,
            head,
            1,
            |e| matches!(e, Event::Reported(x, _) if x == &r),
        )? {
            return Ok(old);
        }
        h.at(&r.attempt)?;
        if !h.actions().next_back().is_some_and(|entry| {
            entry.receipt() == &r.attempt && matches!(entry.event(), Event::Attempted(_))
        }) {
            return Err(Error::Phase);
        }
        let finding = h.finding(&r, src.reader())?;
        h.allow_report(&r, &finding)?;
        self.record(
            head,
            &r.operation,
            &src.identity,
            Event::Reported(r.clone(), finding.clone()),
        )
    }
    /// 仅在当前末尾重查全部报告。最近一次产出或明确检查还要核对当前产物。
    /// 不授权、不写入、不决定交付。历史截点用 [`crate::harnesswork::View::replay`]。
    pub fn inspect<R: Reader>(&self, head: &Receipt, src: &Evidence<R>) -> Result<Progress, Error> {
        let h = self.tracking(head, src)?;
        if h.entries.last().map(Entry::receipt) != Some(head) {
            return Err(Error::Stale);
        }
        let progress = Progress::recorded(h.actions().next_back());
        h.verify(src.reader())?;
        if let Progress::Observed(_, Finding::Produced(x) | Finding::Checked { artifact: x, .. }) =
            &progress
        {
            check_current(head, x, src.reader())?;
        }
        Ok(progress)
    }
}

impl Ledger {
    // 历史事实的完整性和今天能否交付是两件事。
    pub(in crate::harnesswork) fn verify_reports<R: Reader>(
        &self,
        head: &Receipt,
        src: &Evidence<R>,
    ) -> Result<(), Error> {
        let h = self.tracking(head, src)?;
        if h.entries.last().map(Entry::receipt) != Some(head) {
            return Err(Error::Stale);
        }
        h.verify(src.reader())
    }
}
