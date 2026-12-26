//! 可选的单工作控制。受理后立即启用，所有控制由核权后的同一产品写入。
//! 详见 [Ledger::control](super::Ledger::control)。内部标识、凭据与 Debug 不宜直接外发。

use super::{
    Entry, Event, Receipt,
    attempts::{Issue, Reader},
};

/// 全账唯一操作号和经核实的操作者。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Command {
    pub operation: String,
    pub actor: String,
    pub action: Action,
}

/// 受控工作中的显式请求。Start 和 Resume 都不启动任务。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Action {
    Start,
    Pause,
    Resume,
    Dispatch(Receipt),
    Cancel,
    Close,
}

/// 只有首次确认才可触发相应交接。重取不能重新驱动。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Change {
    Applied(Receipt),
    Recovered(Receipt),
}

/// 原产品核实结果。取消处置失败也须已结清责任，否则返回 Issue。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Decision {
    Ready,
    Settled,
    CancelSettled,
    CancelFailed,
}

/// 以原前驱、完整命令和 id 共同定位产品保管的本次核实依据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    pub head: Receipt,
    pub command: Command,
    pub id: String,
    pub decision: Decision,
}
/// 读取原产品已核实的处置，不执行任务，不持锁等 I/O。
pub trait Supervisor: Reader {
    /// Ready 核实当前要求、方法、材料、身份、权限、预算及来源预留。
    /// 封账决定必须覆盖工作内所有执行、审批、取消和回收，不能从文字推断。
    /// 证据不足或不支持时返回 Issue，保留原记录供核实。
    fn certify(&self, head: &Receipt, command: &Command) -> Result<Certificate, Issue>;
}

/// 工作终局。取消不保证撤销副作用，完成不等于产品已经交付。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    Completed,
    Failed,
    Cancelled,
}

/// 账本确认的控制。暂停和取消不需证书，只有 Close 有终局。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub command: Command,
    pub certificate: Option<Certificate>,
    pub outcome: Option<Outcome>,
}

/// 工作阶段。Closing 只会出现在封账批次的历史前缀。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Phase {
    #[default]
    Unmanaged,
    Running,
    Paused,
    Cancelling(Receipt),
    Closing,
    Terminal(Outcome),
}

/// 在指定截点的阶段和已登记派发但尚未报告的意图。执行方是否收到须另核。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub phase: Phase,
    pub dispatched: Option<Receipt>,
}
impl State {
    pub(super) fn observe(&mut self, e: &Entry) {
        match e.event() {
            Event::Controlled(r) => match &r.command.action {
                Action::Start | Action::Resume => self.phase = Phase::Running,
                Action::Pause => self.phase = Phase::Paused,
                Action::Cancel => self.phase = Phase::Cancelling(e.receipt().clone()),
                Action::Dispatch(attempt) => self.dispatched = Some(attempt.clone()),
                Action::Close => {
                    if let Some(outcome) = r.outcome {
                        self.phase = Phase::Terminal(outcome)
                    }
                }
            },
            Event::StepClosed { .. } | Event::PlanClosed(_) => self.phase = Phase::Closing,
            Event::Reported(..) => self.dispatched = None,
            _ => {}
        }
    }
}
