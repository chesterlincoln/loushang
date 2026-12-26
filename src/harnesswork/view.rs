use super::{Admission, Entry, Error, Event, Link, Receipt};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 仅表示指定历史截点的工作记录，不重新验证原始内容或交付有效性。
pub struct View<'a> {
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
        let mut latest = BTreeMap::new();
        for (i, entry) in entries.iter().enumerate() {
            let receipt = entry.receipt();
            if !Arc::ptr_eq(&receipt.owner, &cut.owner)
                || receipt.work != cut.work
                || receipt.sequence != i as u64
            {
                return Err(Error::History);
            }
            if i > 0 {
                let Event::Linked(link) = entry.event() else {
                    return Err(Error::History);
                };
                latest.insert(link.step.as_str(), link);
            }
        }
        Ok(Self {
            admission,
            head,
            latest,
        })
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
