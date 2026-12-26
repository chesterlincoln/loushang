//! 首批工作的进程内准备、调整、人工确认及受理。
//!
//! 由受信宿主持有唯一 [`Goal`] 与原 [`Ledger`]，按 [`Version`] 串行变更。
//! 输入和快照可能包含用户内容，禁止直接记录 Debug 输出。快照没有写入权限。
//! 仅首批用 Goal，多批用 series::Series。均不提供执行、授权、持久恢复或交付。

mod admission;
mod changes;
pub mod series;
#[cfg(test)]
mod tests;

use super::{Error as WorkError, Ledger, Origin, Receipt, Scope, Step, WorkId};
use std::sync::Arc;

const LIMIT: usize = 128;

/// 具有稳定标识的要求。撤下的标识不得再分配。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Requirement {
    pub id: String,
    pub text: String,
    pub acceptance: String,
}

/// 保留原文的需求。要求按优先顺序排列，每项均有验收条件。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Request {
    pub text: String,
    pub requirements: Vec<Requirement>,
}

/// 产品从编译后方法提取的步骤。摘要不取代原方法和完整门槛。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    pub step: Step,
    pub action: String,
    pub evidence: String,
}

/// 产品准备的完整路线投影。来源、环境代次、角色和真实权限由产品逐次核实。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Route {
    /// 准备取样时的版本，调整、确认和分配时沿用。
    pub basis: Version,
    pub method: String,
    pub method_revision: u64,
    /// 同一方法同一修订不可改绑的内容标识。
    pub source: String,
    /// 绑定材料、能力及控制者等代次。失效代次不得复用。
    pub context: String,
    /// 本批最多选取的要求数。
    pub limit: usize,
    pub tasks: Vec<Task>,
    pub origins: Vec<Origin>,
}

/// 只供审阅的批次。selected 为本批有序要求，remaining 按原序保留其余项。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Candidate {
    /// 生成候选时的目标状态序号。
    pub number: u64,
    /// 目标要求修订，与方法修订和状态序号分别计数。
    pub revision: u64,
    pub route: Route,
    pub selected: Vec<String>,
    pub remaining: Vec<String>,
}

/// 宿主核实后的操作。current 须重取产品数据并保留准备时的 basis。
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// 依优先级和容量重新建议，撤销原确认。
    Prepare { route: Route, reason: String },
    /// 显式选择本批要求，撤销原确认。
    Adjust {
        current: Route,
        selected: Vec<String>,
        reason: String,
    },
    /// 修订需求，清空候选和确认。
    Revise { request: Request, reason: String },
    /// 记录经核实的人工决定，不授权也不分配。
    Confirm { current: Route, reviewer: String },
}

/// 重新核对的路线和宿主分配的新身份。binding 指向产品保存的完整冻结快照。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assignment {
    pub current: Route,
    pub work: WorkId,
    pub operation: String,
    pub batch: String,
    pub binding: String,
}
/// 已记录的分配决定。两种结果均耗用本候选，只有 Admitted 可证明受理。
#[derive(Clone, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Disposition {
    Admitted(Receipt),
    Refused(WorkError),
}

/// 原实例签发的状态位置。其他实例即使同名、同序也不能代用。
#[derive(Clone, Debug)]
pub struct Version {
    owner: Arc<()>,
    sequence: u64,
}
impl Version {
    /// 仅供显示和关联，不能据此构造版本。
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}
impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner) && self.sequence == other.sequence
    }
}
impl Eq for Version {}

/// 历史状态。分配后以 outcome 为准，仍留存 reviewer 不代表可以重新分配。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub version: Version,
    /// 目标要求修订，与方法修订和状态序号分别计数。
    pub revision: u64,
    pub request: Arc<Request>,
    pub candidate: Option<Arc<Candidate>>,
    pub reviewer: Option<String>,
    pub command: Option<String>,
    pub change: Option<Arc<Change>>,
    pub assignment: Option<Arc<Assignment>>,
    pub outcome: Option<Disposition>,
}

/// 预检和重试核实错误。工作账本的明确拒绝另见 [`Disposition::Refused`]。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Error {
    Invalid,
    Selection,
    Foreign,
    Stale,
    Changed,
    Conflict,
    Phase,
    Capacity,
    /// 无法核实原受理，必须停止并回查原账本。
    Unverified,
    /// 已耗尽累计批次，与可写变更数 Capacity 分开计算。
    Budget,
    /// 原工作或原始材料核实失败。受理后的启用错误记在 Pending。
    Work(WorkError),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

fn id(s: &str) -> bool {
    s.len() <= 128
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}
/// 保存一个目标的首批工作历史。宿主须保证实例唯一。
pub struct Goal {
    scope: Scope,
    target: String,
    history: Vec<Snapshot>,
}
impl Goal {
    /// 创建要求修订 1、状态序号 0 的全新目标。不得用来恢复已有工作。
    pub fn new(scope: Scope, target: &str, request: Request) -> Result<Self, Error> {
        if !id(&scope.product) || !id(&scope.workspace) || !id(target) || !changes::valid(&request)
        {
            return Err(Error::Invalid);
        }
        Ok(Self {
            scope: scope.clone(),
            target: target.into(),
            history: vec![Snapshot {
                version: Version {
                    owner: Arc::new(()),
                    sequence: 0,
                },
                revision: 1,
                request: Arc::new(request.clone()),
                candidate: None,
                reviewer: None,
                command: None,
                change: None,
                assignment: None,
                outcome: None,
            }],
        })
    }
    /// 目标所在产品和工作区实例。
    pub fn scope(&self) -> &Scope {
        &self.scope
    }
    /// 该作用域中的稳定目标标识。
    pub fn target(&self) -> &str {
        &self.target
    }
    /// 读取最新不可变快照。
    pub fn current(&self) -> &Snapshot {
        &self.history[self.history.len() - 1]
    }
    /// 从创建起的所有快照，最多再追加 128 次变更。
    pub fn history(&self) -> &[Snapshot] {
        &self.history
    }
    /// 按命令号找回原快照。未命中不能证明外部操作从未发生。
    pub fn find(&self, command: &str) -> Option<&Snapshot> {
        self.history
            .iter()
            .find(|s| s.command.as_deref() == Some(command))
    }
    fn prior(&self, command: &str, v: &Version) -> Result<Option<&Snapshot>, Error> {
        if !id(command) {
            return Err(Error::Invalid);
        }
        if !Arc::ptr_eq(&v.owner, &self.current().version.owner) {
            return Err(Error::Foreign);
        }
        if let Some(s) = self.find(command) {
            if s.version.sequence != v.sequence + 1 {
                return Err(Error::Conflict);
            }
            return Ok(Some(s));
        }
        if v != &self.current().version {
            return Err(Error::Stale);
        }
        if matches!(self.current().outcome, Some(Disposition::Admitted(_))) {
            return Err(Error::Phase);
        }
        // 第 0 项为创建时的快照，不计入变更容量。
        if self.history.len() > LIMIT {
            return Err(Error::Capacity);
        }
        Ok(None)
    }
    fn next(&self, command: &str) -> Snapshot {
        let mut s = self.current().clone();
        s.version.sequence += 1;
        s.command = Some(command.into());
        s.change = None;
        s.assignment = None;
        s.outcome = None;
        s
    }
}
