use super::*;

impl ObservationResult {
    fn from_finding(f: &Finding) -> Self {
        match f {
            Finding::Failed(x) => Self::Failed(*x),
            Finding::Produced(x) => Self::Produced(x.clone()),
            Finding::Checked { artifact, verdict } => Self::Checked {
                artifact: artifact.clone(),
                verdict: *verdict,
            },
            Finding::Stopped { cancel, dispatched } => Self::Stopped {
                cancel: cancel.sequence(),
                dispatched: *dispatched,
            },
        }
    }
}
impl Readback {
    fn original<T>(&self, answer: Result<Original<T>, Issue>) -> Result<T, Fault> {
        let o = answer.map_err(Fault::Evidence)?;
        if o.ledger != self.mark.ledger || o.work != self.mark.work {
            return Err(Fault::Foreign);
        }
        Ok(o.value)
    }
    fn event(&self, r: &Receipt) -> Result<&Event, Fault> {
        self.history
            .get(r.sequence() as usize)
            .filter(|e| e.receipt() == r)
            .map(Entry::event)
            .ok_or(Fault::InvalidHistory)
    }
    /// 依次核对原受理、全部报告以及最新产出、检查或待检查的相关产物。
    /// 每次独立读取，首次不符即返回错误，不影响历史。普通交接和控制证书
    /// 原文不在核实范围，成功不代表工作完成或当前可交付。
    pub fn audit(&self, reader: &impl ArchiveReader) -> Result<Support, Fault> {
        let v = self.view()?;
        if &self.original(reader.admission(&self.mark.work))? != v.admission() {
            return Err(Fault::Mismatch);
        }
        let mut reports = 0;
        for e in &self.history {
            let Event::Reported(report, f) = e.event() else {
                continue;
            };
            let Event::Attempted(a) = self.event(&report.attempt)? else {
                return Err(Fault::InvalidHistory);
            };
            let Event::Linked(l) = self.event(&report.link)? else {
                return Err(Fault::InvalidHistory);
            };
            let x = self.original(reader.read(&l.source))?;
            if x.source != l.source
                || x.attempt != report.attempt.sequence()
                || x.actor != a.actor
                || x.effect != a.effect
                || x.subject != a.subject.as_ref().map(Receipt::sequence)
                || x.result != ObservationResult::from_finding(f)
            {
                return Err(Fault::Mismatch);
            }
            reports += 1;
        }
        let expected = match v.progress() {
            Progress::Observed(_, Finding::Produced(x) | Finding::Checked { artifact: x, .. }) => {
                Some(x)
            }
            Progress::Pending(r) => match self.event(r)? {
                Event::Attempted(Attempt {
                    subject: Some(s), ..
                }) => match self.event(s)? {
                    Event::Reported(_, Finding::Produced(x)) => Some(x),
                    _ => return Err(Fault::InvalidHistory),
                },
                _ => None,
            },
            _ => None,
        };
        if let Some(x) = expected
            && &self.original(reader.current(&self.mark.work))? != x
        {
            return Err(Fault::Outdated);
        }
        Ok(Support {
            reports,
            material: expected.cloned(),
        })
    }
}
