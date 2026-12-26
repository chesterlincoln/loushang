use super::{Admission, Entry, Error, Event, Link, Origin, Receipt, Scope, WorkId};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const WORK_LIMIT: usize = 256;
pub(super) const LINK_LIMIT: usize = 16_384;
const LIST_LIMIT: usize = 128;

pub(super) fn id(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn valid_origin(o: &Origin) -> bool {
    id(&o.store) && id(&o.session) && id(&o.branch)
}

mod attempts;
mod lifecycle;
struct History {
    control: lifecycle::Control,
    // 只索引尝试意图及其报告，按工作内位置交替追加。普通来源不会加入。
    actions: Vec<usize>,
    reader: Option<Arc<()>>,
    entries: Vec<Entry>,
    steps: BTreeSet<String>,
    last: BTreeMap<Origin, u64>,
}

impl History {
    fn prepare(a: &Admission) -> Result<Self, Error> {
        if ![
            &a.operation,
            &a.work.id,
            &a.target,
            &a.batch,
            &a.method,
            &a.binding,
        ]
        .into_iter()
        .all(|s| id(s))
            || a.revision == 0
            || a.method_revision == 0
            || !(1..=LIST_LIMIT).contains(&a.steps.len())
            || !(1..=LIST_LIMIT).contains(&a.origins.len())
        {
            return Err(Error::Invalid);
        }
        let mut steps = BTreeSet::new();
        for step in &a.steps {
            if !id(&step.id) || !id(&step.role) || !steps.insert(step.id.clone()) {
                return Err(Error::Invalid);
            }
        }
        let mut last = BTreeMap::new();
        for origin in &a.origins {
            if !valid_origin(origin) || last.insert(origin.clone(), 0).is_some() {
                return Err(Error::Invalid);
            }
        }
        Ok(Self {
            actions: Vec::new(),
            control: lifecycle::Control::default(),
            reader: None,
            entries: Vec::new(),
            steps,
            last,
        })
    }
}

/// 一个产品工作区内的唯一内存账本。最多 256 次受理和合计 16384 次交接。
pub struct Ledger {
    #[cfg(target_os = "linux")]
    reserved: BTreeSet<String>,
    archive: std::sync::OnceLock<[u8; 16]>,
    effects: BTreeSet<String>,
    scope: Scope,
    owner: Arc<()>,
    works: BTreeMap<String, History>,
    operations: BTreeMap<String, Receipt>,
    batches: BTreeSet<(String, String)>,
    positions: BTreeSet<(Origin, u64)>,
}

impl Ledger {
    #[cfg(target_os = "linux")]
    pub(super) fn reserve_work(&mut self, id: &str) -> Result<(), super::custody::Error> {
        use super::custody::Error as E;
        if self.works.contains_key(id) || self.reserved.contains(id) {
            return Err(E::Occupied);
        }
        if self.reserved.len() >= WORK_LIMIT || self.works.len() >= WORK_LIMIT {
            return Err(E::Capacity);
        }
        self.reserved.insert(id.to_owned());
        Ok(())
    }

    // 单项账本复用全局位置索引及计数。避免每次提交都遍历旧交接。
    #[cfg(target_os = "linux")]
    pub(super) fn has_position(&self, source: &super::Source) -> bool {
        self.positions
            .contains(&(source.origin.clone(), source.position))
    }
    #[cfg(target_os = "linux")]
    pub(super) fn remaining_links(&self) -> usize {
        LINK_LIMIT - self.positions.len()
    }

    #[cfg(target_os = "linux")]
    pub(super) fn bind_replay(
        &mut self,
        key: &super::custody::Key,
        reader: Arc<()>,
    ) -> Result<(), Error> {
        if self.works.len() != 1 || self.scope != key.work.scope {
            return Err(Error::Foreign);
        }
        let history = self.works.get_mut(&key.work.id).ok_or(Error::UnknownWork)?;
        self.archive.set(key.ledger).map_err(|_| Error::Conflict)?;
        history.reader = Some(reader);
        self.reserved.insert(key.work.id.clone());
        Ok(())
    }

    /// 仅新建，不加载历史。同一作用域的新账本不接管原实例。
    pub fn new(scope: Scope) -> Result<Self, Error> {
        if !id(&scope.product) || !id(&scope.workspace) {
            return Err(Error::Invalid);
        }
        Ok(Self {
            // 只复制已校验的实际内容，不长期持有调用方多余的分配。
            scope: scope.clone(),
            #[cfg(target_os = "linux")]
            reserved: BTreeSet::new(),
            archive: std::sync::OnceLock::new(),
            effects: BTreeSet::new(),
            owner: Arc::new(()),
            works: BTreeMap::new(),
            operations: BTreeMap::new(),
            batches: BTreeSet::new(),
            positions: BTreeSet::new(),
        })
    }

    /// 原账本随机标识，和完整 WorkId 共同定位已存历史，不提供权限。
    /// 需要留存时，务必在任何外部操作前初始化并关联原库。
    ///
    /// # Panics
    ///
    /// 首次生成 UUID v4 要求操作系统随机源可用。失败时不得继续该次准备。
    pub fn archive_id(&self) -> [u8; 16] {
        *self
            .archive
            .get_or_init(|| *uuid::Uuid::new_v4().as_bytes())
    }

    // 只用于销毁单工作回放账本。将事件移交只读视图，不携带可写索引。
    pub(super) fn into_replayed(self) -> Option<Vec<Entry>> {
        if self.works.len() != 1 {
            return None;
        }
        self.works.into_values().next().map(|h| h.entries)
    }

    // 仅供工作区内部的多批目标冻结原账本身份，调用方不能改绑。
    pub(super) fn binding(&self) -> (&Scope, &Arc<()>) {
        (&self.scope, &self.owner)
    }

    /// 查找原操作的确认位置。未命中不表示外部操作从未执行。
    pub fn find(&self, operation: &str) -> Option<Receipt> {
        self.operations.get(operation).cloned()
    }

    /// 本工作在该账本的完整历史。需要跨写入或释放写者后查看时请保留副本。
    pub fn history(&self, work: &WorkId) -> Result<&[Entry], Error> {
        if work.scope != self.scope {
            return Err(Error::Scope);
        }
        self.works
            .get(&work.id)
            .map(|h| h.entries.as_slice())
            .ok_or(Error::UnknownWork)
    }

    fn previous(&self, operation: &str) -> Result<Option<&Entry>, Error> {
        let Some(receipt) = self.operations.get(operation) else {
            return Ok(None);
        };
        // 序号由本实例签发，含控制和四条封账记录每工作至多 16903 条。
        let entries = self.history(receipt.work())?;
        let entry = entries
            .get(receipt.sequence as usize)
            .ok_or(Error::History)?;
        Ok(Some(entry))
    }

    /// 冻结新工作及其来源名单，返回序号 0。同操作号同输入重取原回执。
    pub fn accept(&mut self, admission: Admission) -> Result<Receipt, Error> {
        if admission.work.scope != self.scope {
            return Err(Error::Scope);
        }
        let mut history = History::prepare(&admission)?;
        if let Some(entry) = self.previous(&admission.operation)? {
            return match entry.event() {
                Event::Accepted(a) if a == &admission => Ok(entry.receipt.clone()),
                _ => Err(Error::Conflict),
            };
        }
        let batch = (admission.target.clone(), admission.batch.clone());
        if self.works.contains_key(&admission.work.id) || self.batches.contains(&batch) {
            return Err(Error::Conflict);
        }
        if self.works.len() >= WORK_LIMIT {
            return Err(Error::Capacity);
        }

        let receipt = Receipt {
            owner: self.owner.clone(),
            work: admission.work.clone(),
            sequence: 0,
        };
        history.entries.push(Entry {
            receipt: receipt.clone(),
            event: Event::Accepted(admission.clone()),
        });
        self.operations
            .insert(admission.operation.clone(), receipt.clone());
        self.batches.insert(batch);
        self.works.insert(admission.work.id.clone(), history);
        Ok(receipt)
    }

    /// 基于预期末尾登记已核实的来源。重试须提交同一前驱和完全相同的 Link。
    pub fn link(&mut self, head: &Receipt, link: Link) -> Result<Receipt, Error> {
        if !Arc::ptr_eq(&head.owner, &self.owner) {
            return Err(Error::Foreign);
        }
        let source = &link.source;
        if source.work.scope != self.scope {
            return Err(Error::Scope);
        }
        if source.work != head.work {
            return Err(Error::Foreign);
        }
        if !id(&link.operation)
            || !id(&link.step)
            || !id(&source.version)
            || source.position == 0
            || !valid_origin(&source.origin)
        {
            return Err(Error::Invalid);
        }

        // 先处理重试。完全相同的来源已确定账本和工作，序号可唯一辨别前驱。
        if let Some(entry) = self.previous(&link.operation)? {
            return match entry.event() {
                Event::Linked(old)
                    if old == &link && entry.receipt.sequence == head.sequence + 1 =>
                {
                    Ok(entry.receipt.clone())
                }
                _ => Err(Error::Conflict),
            };
        }
        let history = self
            .works
            .get_mut(&head.work.id)
            .ok_or(Error::UnknownWork)?;
        if history.entries.last().map(Entry::receipt) != Some(head) {
            return Err(Error::Stale);
        }
        if matches!(
            history.control.state.phase,
            super::lifecycle::Phase::Terminal(_)
        ) {
            return Err(Error::Phase);
        }
        let last = history.last.get_mut(&source.origin).ok_or(Error::Foreign)?;
        if !history.steps.contains(&link.step) {
            return Err(Error::UnknownStep);
        }
        let position = (source.origin.clone(), source.position);
        if self.positions.contains(&position) {
            return Err(Error::Conflict);
        }
        if source.position <= *last {
            return Err(Error::Stale);
        }
        if self.positions.len() >= LINK_LIMIT {
            return Err(Error::Capacity);
        }

        // 从这里起没有可恢复失败。外部读者不能在独占写入中途取得视图。
        let receipt = Receipt {
            sequence: head.sequence + 1,
            ..head.clone()
        };
        history.entries.push(Entry {
            receipt: receipt.clone(),
            event: Event::Linked(link.clone()),
        });
        *last = source.position;
        self.positions.insert(position);
        self.operations
            .insert(link.operation.clone(), receipt.clone());
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests;
