//! 两步工作中的尝试和已核实来源。仅供已核权的产品装配使用。
//! 产品须按原绑定核实真实身份、材料和方法，持有唯一写者并在登记前预留全部
//! 必需来源交接位置。内部标识和 Debug 可能包含敏感信息，不可直接外发。
use super::{Entry, Event, Receipt, Source, WorkId};
use std::sync::Arc;

/// 一次待核实的意图。operation 是新命令号，effect 是账本内唯一的副作用键。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub operation: String,
    pub step: String,
    pub actor: String,
    pub effect: String,
    /// 生产时为空，独立复查须指定生产报告回执。
    pub subject: Option<Receipt>,
}
/// 关联已登记的原意图和后续同一步交接。结果只能由原库读取。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub operation: String,
    pub attempt: Receipt,
    pub link: Receipt,
}
/// 受测产物及不可复用的内容与环境代次，回滚也必须换代。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub id: String,
    pub version: String,
}
/// 独立检查完成后的明确结论，不决定交付。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Verdict {
    Passed,
    Rejected,
}
/// 已核实且收尾的操作失败。未能查明结果时返回 Issue。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Failure {
    Execution,
    Input,
}
/// 原库核实的单次尝试结果，受理与交付另行核实。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Finding {
    /// 原持有者证明已停止或未启动。须绑定本工作取消请求和真实派发状态。
    Stopped {
        cancel: Receipt,
        dispatched: bool,
    },
    Produced(Artifact),
    Checked {
        artifact: Artifact,
        verdict: Verdict,
    },
    Failed(Failure),
}
/// 历史进展。历史通过的当前有效性须另用 Ledger::inspect 核实。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Progress {
    Idle,
    Pending(Receipt),
    Observed(Receipt, Finding),
}
/// 来源未能核实的原因，不能用空结果或执行失败代替。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Issue {
    Missing,
    Busy,
    Denied,
    Corrupt,
    Unconfirmed,
    TimedOut,
    Unsupported,
}
/// 由受信产品按原来源和冻结方法取得，须核实身份、授权、材料和实际收尾。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proof {
    pub source: Source,
    pub attempt: Receipt,
    pub actor: String,
    pub effect: String,
    pub subject: Option<Receipt>,
    pub finding: Finding,
}
impl Progress {
    pub(super) fn recorded(entry: Option<&Entry>) -> Self {
        match entry.map(|e| (e.receipt(), e.event())) {
            Some((receipt, Event::Attempted(_))) => Self::Pending(receipt.clone()),
            Some((receipt, Event::Reported(_, finding))) => {
                Self::Observed(receipt.clone(), finding.clone())
            }
            _ => Self::Idle,
        }
    }
}

/// 受信宿主提供同一核实截点的同步只读访问。不可回调账本或持锁等待外部 I/O。
/// 每次读取须按 WorkId 和 binding 核实方法声明、预期产物、完整门槛及材料。
pub trait Reader {
    /// 核对完整固定来源和实际处置。未收尾或不能证实时返回 Issue。
    fn read(&self, source: &Source) -> Result<Proof, Issue>;
    /// 核对原工作当前的完整产物与受测环境。不可按同名文件推断身份。
    fn current(&self, work: &WorkId) -> Result<Artifact, Issue>;
}
/// 受控工作在 Start 成功时绑定本实例，普通工作在首次登记尝试时绑定。
/// 之后只能使用同一实例。身份相符不能代替底层来源真实性核验。
pub struct Evidence<R> {
    pub(super) identity: Arc<()>,
    reader: R,
}
impl<R: Reader> Evidence<R> {
    /// 构建新身份。不可用同名读取器接管已绑定工作。
    pub fn new(reader: R) -> Self {
        Self {
            identity: Arc::new(()),
            reader,
        }
    }
    /// 原读取适配器的共享引用，宿主不得改绑其依赖。
    pub fn reader(&self) -> &R {
        &self.reader
    }
}
