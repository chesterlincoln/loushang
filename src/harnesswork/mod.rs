//! 工作受理、跨会话来源、尝试与可选派发控制。只供已核权的可信宿主使用。
//! 普通写入限定原进程和原账本。跨进程历史由 [`rebuild`] 只读核实。
//! Linux 上可选用 `custody` 逐笔保管工作记录。专用单工作可显式核权后用 custody::resume 续写。
//!
//! 每个作用域由唯一 [`Ledger`] 记录。用 [`Ledger::accept`] 冻结工作，
//! [`Ledger::link`] 登记原会话已确认的引用，[`View::replay`] 只读重建一个截点。
//! 不执行任务、不授予权限，也不保存原文或评估交付。内部标识不应直接外发。

mod ledger;
mod view;
pub use ledger::Ledger;
pub use view::View;

use std::sync::Arc;

/// 稳定的产品及工作区实例，不能使用可重名的展示名称。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub product: String,
    pub workspace: String,
}

/// 由受信所有者分配。不同履约即使采用同一方法也必须使用独立身份。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkId {
    pub scope: Scope,
    pub id: String,
}

/// 原库实例、会话、分支三者共同定位一条来源序列。
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Origin {
    pub store: String,
    pub session: String,
    pub branch: String,
}

/// 完整计划中一个步骤的标识和角色。名单不能证明真实操作者身份。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub id: String,
    pub role: String,
}

/// 冻结工作受理参数。revision 是目标要求修订，binding 引用产品保管的完整不可变快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admission {
    pub operation: String,
    pub work: WorkId,
    pub target: String,
    pub revision: u64,
    pub batch: String,
    pub method: String,
    pub method_revision: u64,
    pub binding: String,
    pub steps: Vec<Step>,
    pub origins: Vec<Origin>,
}

/// 已由原持有者核实的来源。position 是分支内正提交号，version 是原记录的固定版本。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub work: WorkId,
    pub origin: Origin,
    pub position: u64,
    pub version: String,
}

/// 一条非生命周期的来源交接。使用与受理不同的操作号。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub operation: String,
    pub step: String,
    pub source: Source,
}

/// 错误无输入正文。无论哪种可恢复拒绝，历史与操作索引都不变。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Invalid,
    Scope,
    UnknownWork,
    Conflict,
    Foreign,
    UnknownStep,
    Stale,
    History,
    Capacity,
    /// 当前尝试阶段或方法形状不允许。
    Phase,
    /// 检查主体曾登记生产意图。
    Participant,
    /// 凭据与原关联或已记录的内容不符。
    Mismatch,
    /// 受测产物和当前版本不符。
    Outdated,
    /// 当前无法核实必要材料。
    Evidence(attempts::Issue),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for Error {}

/// 原账本或单次只读重建中的进程内位置。仅用于取证和比较，不能用作写入许可。
#[derive(Clone, Debug)]
pub struct Receipt {
    owner: Arc<()>,
    work: WorkId,
    sequence: u64,
}

impl PartialEq for Receipt {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
            && self.work == other.work
            && self.sequence == other.sequence
    }
}

impl Eq for Receipt {}

impl Receipt {
    pub fn work(&self) -> &WorkId {
        &self.work
    }
    /// 工作内连续序号，受理为 0。
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}

/// 工作受理、来源、尝试与报告。仅凭交接不能证明已执行或通过。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Event {
    /// 单次控制的确认，Close 为封账批次最后一项。
    Controlled(Box<lifecycle::Record>),
    /// 步骤归结。没有与最新生产相符的报告时为空。
    StepClosed {
        step: String,
        report: Option<Receipt>,
    },
    /// 两个步骤归结之后、工作终局之前的计划结论。
    PlanClosed(lifecycle::Outcome),
    Accepted(Admission),
    Linked(Link),
    Attempted(attempts::Attempt),
    Reported(attempts::Report, attempts::Finding),
}

/// 不可变历史项，回执只能在同一账本或同一次重建内比较。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    receipt: Receipt,
    event: Event,
}

impl Entry {
    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }
    pub fn event(&self) -> &Event {
        &self.event
    }
}

pub mod attempts;
pub mod goal;
pub mod lifecycle;

pub mod rebuild;

#[cfg(target_os = "linux")]
pub mod custody;
