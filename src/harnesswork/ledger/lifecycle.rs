use super::{History, Ledger, attempts::check_current, id};
use crate::harnesswork::{Entry, Error, Event, Receipt, attempts::*, lifecycle::*};

const PAUSE_LIMIT: usize = 64;
const CLOSE_WIDTH: u64 = 4;

/// 派发位置不等于意图位置。前者用来排除派发前的来源，后者绑定实际调用。
#[derive(Default)]
pub(super) struct Control {
    pub(super) state: State,
    pub(super) dispatched_at: Option<u64>,
    pub(super) pauses: usize,
}

impl Control {
    pub(super) fn observe(&mut self, entry: &Entry) {
        self.state.observe(entry);
        match entry.event() {
            Event::Controlled(record) => match record.command.action {
                Action::Pause => self.pauses += 1,
                Action::Dispatch(_) => self.dispatched_at = Some(entry.receipt().sequence()),
                _ => {}
            },
            Event::Reported(..) => self.dispatched_at = None,
            _ => {}
        }
    }
}

impl History {
    pub(super) fn allow_attempt(&self) -> Result<(), Error> {
        match self.control.state.phase {
            Phase::Running | Phase::Unmanaged => Ok(()),
            _ => Err(Error::Phase),
        }
    }

    pub(super) fn allow_report(&self, report: &Report, finding: &Finding) -> Result<(), Error> {
        let state = &self.control.state;
        match (&state.phase, finding) {
            (Phase::Cancelling(request), Finding::Stopped { cancel, dispatched })
                if request == cancel
                    && report.link.sequence() > request.sequence()
                    && *dispatched == state.dispatched.is_some() =>
            {
                Ok(())
            }
            (_, Finding::Stopped { .. }) => Err(Error::Mismatch),
            (Phase::Unmanaged, _) => Ok(()),
            _ if state.dispatched.as_ref() == Some(&report.attempt) => {
                let position = self.control.dispatched_at.ok_or(Error::History)?;
                if report.link.sequence() <= position {
                    return Err(Error::Mismatch);
                }
                Ok(())
            }
            _ => Err(Error::Phase),
        }
    }

    // 检查准备和真正派发之间产物也可能换代。意图未结时要沿 subject 回查原产物。
    fn check_material(&self, reader: &impl Reader) -> Result<(), Error> {
        self.verify(reader)?;
        let Some(latest) = self.actions().next_back() else {
            return Ok(());
        };
        let event = match latest.event() {
            Event::Attempted(Attempt {
                subject: Some(r), ..
            }) => self.at(r)?,
            event => event,
        };
        if let Event::Reported(_, Finding::Produced(a) | Finding::Checked { artifact: a, .. }) =
            event
        {
            check_current(latest.receipt(), a, reader)?;
        }
        Ok(())
    }

    fn ready(&self, head: &Receipt, action: &Action, reader: &impl Reader) -> Result<(), Error> {
        let state = &self.control.state;
        match (&state.phase, action) {
            (Phase::Unmanaged, Action::Start) if head.sequence() == 0 => {
                let Event::Accepted(a) = self.at(head)? else {
                    return Err(Error::History);
                };
                if !matches!(&a.steps[..], [x, y] if x.role != y.role) {
                    return Err(Error::Phase);
                }
                Ok(())
            }
            (Phase::Paused, Action::Resume) => self.check_material(reader),
            (Phase::Running, Action::Dispatch(intent))
                if state.dispatched.is_none()
                    && self.actions().next_back().is_some_and(|entry| {
                        entry.receipt() == intent && matches!(entry.event(), Event::Attempted(_))
                    }) =>
            {
                self.check_material(reader)
            }
            _ => Err(Error::Phase),
        }
    }

    fn close(
        &self,
        head: &Receipt,
        c: &Command,
        reader: &impl Supervisor,
    ) -> Result<(Certificate, Outcome), Error> {
        let latest = self.actions().next_back().map(Entry::event);
        if matches!(latest, Some(Event::Attempted(_))) {
            return Err(Error::Phase);
        }
        match self.control.state.phase {
            Phase::Running => {
                let outcome = match latest {
                    Some(Event::Reported(
                        _,
                        Finding::Checked {
                            verdict: Verdict::Passed,
                            ..
                        },
                    )) => Outcome::Completed,
                    Some(Event::Reported(
                        _,
                        Finding::Checked {
                            verdict: Verdict::Rejected,
                            ..
                        }
                        | Finding::Failed(_),
                    )) => Outcome::Failed,
                    _ => return Err(Error::Phase),
                };
                self.check_material(reader)?;
                let proof = certificate(head, c, reader)?;
                if proof.decision != Decision::Settled {
                    return Err(Error::Mismatch);
                }
                Ok((proof, outcome))
            }
            Phase::Cancelling(_) => {
                // 只复核原始处置。即使原产物已经换代，取消也必须能收尾。
                self.verify(reader)?;
                let proof = certificate(head, c, reader)?;
                let outcome = match proof.decision {
                    Decision::CancelSettled => Outcome::Cancelled,
                    Decision::CancelFailed => Outcome::Failed,
                    _ => return Err(Error::Mismatch),
                };
                Ok((proof, outcome))
            }
            _ => Err(Error::Phase),
        }
    }

    fn decide(
        &self,
        head: &Receipt,
        c: &Command,
        reader: &impl Supervisor,
    ) -> Result<Record, Error> {
        let mut record = Record {
            command: c.clone(),
            certificate: None,
            outcome: None,
        };
        match c.action {
            Action::Pause if self.control.state.phase == Phase::Running => {
                if self.control.pauses >= PAUSE_LIMIT {
                    return Err(Error::Capacity);
                }
            }
            Action::Cancel
                if matches!(self.control.state.phase, Phase::Running | Phase::Paused) => {}
            Action::Start | Action::Resume | Action::Dispatch(_) => {
                self.ready(head, &c.action, reader)?;
                let proof = certificate(head, c, reader)?;
                if proof.decision != Decision::Ready {
                    return Err(Error::Mismatch);
                }
                record.certificate = Some(proof);
            }
            Action::Close => {
                let (proof, outcome) = self.close(head, c, reader)?;
                record.certificate = Some(proof);
                record.outcome = Some(outcome);
            }
            _ => return Err(Error::Phase),
        }
        Ok(record)
    }

    fn closure(&self, outcome: Outcome) -> Result<[Event; 3], Error> {
        let Some(Event::Accepted(admission)) = self.entries.first().map(Entry::event) else {
            return Err(Error::History);
        };
        let [make, check] = admission.steps.as_slice() else {
            return Err(Error::History);
        };
        let mut reports = [None, None];
        for entry in self.actions() {
            if let Event::Reported(report, _) = entry.event() {
                let Event::Attempted(intent) = self.at(&report.attempt)? else {
                    return Err(Error::History);
                };
                if intent.subject.is_none() {
                    reports = [Some(entry.receipt().clone()), None];
                } else {
                    reports[1] = Some(entry.receipt().clone());
                }
            }
        }
        let [production, review] = reports;
        Ok([
            Event::StepClosed {
                step: make.id.clone(),
                report: production,
            },
            Event::StepClosed {
                step: check.id.clone(),
                report: review,
            },
            Event::PlanClosed(outcome),
        ])
    }
}

fn certificate(
    head: &Receipt,
    c: &Command,
    reader: &impl Supervisor,
) -> Result<Certificate, Error> {
    let proof = reader.certify(head, c).map_err(Error::Evidence)?;
    if proof.head != *head || proof.command != *c || !id(&proof.id) {
        return Err(Error::Mismatch);
    }
    // 只保留校验过的实际内容，避免适配器传入超量预分配。
    Ok(proof.clone())
}

impl Ledger {
    /// 控制单个受理的双步骤工作。对受控工作，在受理同一独占段内立即 Start，
    /// 失败时隔离该工作，禁止退回普通尝试。每次调用前产品须重新核权，
    /// 包括不调用 certify 的 Pause 和 Cancel。每工作最多暂停 64 次。
    ///
    /// 仅首次 Applied 在同一短临界段交接派发或取消。原执行者紧邻启动核实
    /// 版本和权限，等待和回收在锁外进行。Recovered 只读原回执，严禁重发。
    /// 未决结果、断连和等待超时都不能当作清理成功。Close 返回最终工作回执。
    pub fn control<R: Supervisor>(
        &mut self,
        head: &Receipt,
        c: Command,
        src: &Evidence<R>,
    ) -> Result<Change, Error> {
        let h = self.tracking(head, src)?;
        if !id(&c.actor) {
            return Err(Error::Invalid);
        }
        let width = if c.action == Action::Close {
            CLOSE_WIDTH
        } else {
            1
        };
        if let Some(old) = self.retry(
            &c.operation,
            head,
            width,
            |e| matches!(e,Event::Controlled(r) if r.command==c),
        )? {
            return Ok(Change::Recovered(old));
        }
        let record = h.decide(head, &c, src.reader())?;
        let closure = record.outcome.map(|end| h.closure(end)).transpose()?;
        let events = closure
            .into_iter()
            .flatten()
            .chain([Event::Controlled(Box::new(record))]);
        let batch: Vec<Entry> = events
            .enumerate()
            .map(|(i, event)| Entry {
                receipt: Receipt {
                    sequence: head.sequence() + i as u64 + 1,
                    ..head.clone()
                },
                event,
            })
            .collect();
        let receipt = batch.last().ok_or(Error::History)?.receipt().clone();
        let h = self
            .works
            .get_mut(&head.work.id)
            .ok_or(Error::UnknownWork)?;
        // 从这里开始没有可恢复失败，也不调用产品。中间归结只会出现在历史截点。
        h.reader.get_or_insert_with(|| src.identity.clone());
        for entry in batch {
            h.control.observe(&entry);
            h.entries.push(entry);
        }
        self.operations.insert(c.operation.clone(), receipt.clone());
        Ok(Change::Applied(receipt))
    }
}
