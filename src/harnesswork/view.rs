use super::attempts::Progress;
use super::{Admission, Entry, Error, Event, Link, Receipt};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 仅表示指定历史截点的工作记录，不重新验证原始内容或交付有效性。
pub struct View<'a> {
    lifecycle: super::lifecycle::State,
    progress: Progress,
    admission: &'a Admission,
    head: &'a Receipt,
    latest: BTreeMap<&'a str, &'a Link>,
}

impl<'a> View<'a> {
    /// 必须使用独立确认的 cut，并提供从 0 到 cut 恰好完整的历史。
    /// 同一实例、同一工作和连续位置共同标识已确认且不可覆盖的记录。
    pub fn replay(cut: &Receipt, entries: &'a [Entry]) -> Result<Self, Error> {
        let Some(Entry {
            event: Event::Accepted(admission),
            ..
        }) = entries.first()
        else {
            return Err(Error::History);
        };
        let head = entries.last().ok_or(Error::History)?.receipt();
        if head != cut || entries.len() != cut.sequence as usize + 1 {
            return Err(Error::History);
        }
        let mut lifecycle = super::lifecycle::State::default();
        let mut action = None;
        let mut latest = BTreeMap::new();
        for (i, entry) in entries.iter().enumerate() {
            let receipt = entry.receipt();
            if !Arc::ptr_eq(&receipt.owner, &cut.owner)
                || receipt.work != cut.work
                || receipt.sequence != i as u64
            {
                return Err(Error::History);
            }
            lifecycle.observe(entry);
            if i > 0 {
                match entry.event() {
                    Event::Linked(link) => {
                        latest.insert(link.step.as_str(), link);
                    }
                    Event::Attempted(_) | Event::Reported(_, _) => action = Some(entry),
                    Event::Controlled(_) | Event::StepClosed { .. } | Event::PlanClosed(_) => {}
                    Event::Accepted(_) => return Err(Error::History),
                }
            }
        }
        Ok(Self {
            lifecycle,
            progress: Progress::recorded(action),
            admission,
            head,
            latest,
        })
    }

    /// 只读截点的控制阶段与已派发意图。请同时展示 progress，避免把单次通过误作终局。
    pub fn lifecycle(&self) -> &super::lifecycle::State {
        &self.lifecycle
    }
    /// 该历史截点最后一次尝试的进展。无原库读取，不证明当前仍有效。
    pub fn progress(&self) -> &Progress {
        &self.progress
    }
    /// 原受理版本的描述及产品快照引用。
    pub fn admission(&self) -> &Admission {
        self.admission
    }

    /// 此视图截至的回执，可能早于当前末尾。
    pub fn head(&self) -> &Receipt {
        self.head
    }

    /// 按工作序号取指定步骤最近的交接，未知步骤或无来源时返回 None。
    pub fn latest(&self, step: &str) -> Option<&Link> {
        self.latest.get(step).copied()
    }
}
