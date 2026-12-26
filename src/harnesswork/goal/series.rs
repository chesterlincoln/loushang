//! 进程内同一目标多批串行准入。由唯一受信宿主和原工作账本共同使用。
//!
//! 以 [Series::apply] 提交命令，按 [Series::find] 核实受理和启用。
//! 工作通过不决定目标交付。历史和 Debug 可能包含用户输入，不能直接外发。

mod admission;
mod evidence;

use super::{Assignment, Change, Disposition, Error, Goal, LIMIT, Request, Snapshot, Version, id};
use crate::harnesswork::{
    Error as WorkError, Ledger, Receipt,
    attempts::{Evidence, Issue},
    lifecycle::{Command, Outcome, Supervisor},
};
use std::sync::Arc;

const MAX_BATCHES: usize = 32;

/// 一次显式目标动作。暂停不改变当前工作的派发和清理责任。
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Action {
    Pause,
    Resume,
    Edit(Change),
    Assign {
        input: Box<Assignment>,
        start: Command,
    },
    Activate(Command),
    Record(Receipt),
}

/// 尚未登记终局的原受理。仅已启用的工作可按工作控制协议继续。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub assigned: Version,
    pub admission: Receipt,
    /// 无 started 时保持隔离。issue 也为空表示未获启用回调的确定返回。
    pub started: Option<Receipt>,
    pub issue: Option<WorkError>,
}

/// 最近一次已登记的工作及其原始要求修订。feedback 指向真实失败报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Previous {
    pub assigned: Version,
    pub revision: u64,
    pub terminal: Receipt,
    pub outcome: Outcome,
    pub feedback: Option<Receipt>,
}

/// 产品持有的核实依据。id 定位完整原文，不能把模型输出直接转为批准。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approval {
    pub id: String,
    pub basis: Version,
    pub action: Action,
    pub previous: Option<Receipt>,
    pub feedback: Option<Receipt>,
}

/// 产品负责核实原方法、要求、材料、策略、权限和实际余量。
pub trait Policy: Supervisor {
    /// Resume、Prepare 和 Assign 在同一核实截点回查。
    /// 同步只读，禁止重入或持锁等待。失败反馈必须实际进入新策略。
    fn confirm(&self, state: &Checkpoint, action: &Action) -> Result<Approval, Issue>;
}

/// 不可改写的命令结果。历史状态不能用作当前派发授权。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub snapshot: Snapshot,
    pub action: Option<Arc<Action>>,
    pub limit: usize,
    pub used: usize,
    pub paused: bool,
    pub pending: Option<Pending>,
    pub previous: Option<Previous>,
    pub approval: Option<Arc<Approval>>,
}

/// 从新目标开始。在原实例存活期间使用，原写者不得把可变账本暴露给普通调用方。
pub struct Series {
    goal: Goal,
    log: Vec<Checkpoint>,
    ledger: Arc<()>,
    evidence: Arc<()>,
}

impl Series {
    /// 固定原账本、原证据适配器和 1–32 的批次上限。不得借新建绕过旧责任。
    pub fn new<R: Policy>(
        target: &str,
        request: Request,
        limit: usize,
        ledger: &Ledger,
        src: &Evidence<R>,
    ) -> Result<Self, Error> {
        if !(1..=MAX_BATCHES).contains(&limit) {
            return Err(Error::Invalid);
        }
        let (scope, owner) = ledger.binding();
        let goal = Goal::new(scope.clone(), target, request)?;
        let initial = Checkpoint {
            snapshot: goal.current().clone(),
            action: None,
            limit,
            used: 0,
            paused: false,
            pending: None,
            previous: None,
            approval: None,
        };
        Ok(Self {
            goal,
            log: vec![initial],
            ledger: owner.clone(),
            evidence: src.identity.clone(),
        })
    }

    /// 最新截点。仍需另查工作账本和现行权限。
    pub fn current(&self) -> &Checkpoint {
        &self.log[self.log.len() - 1]
    }

    /// 从序号 0 起，最多再登记 128 次变更。
    pub fn history(&self) -> &[Checkpoint] {
        &self.log
    }

    /// 查原命令。空查不能证明外部操作未发生。
    pub fn find(&self, command: &str) -> Option<&Checkpoint> {
        self.log
            .iter()
            .find(|c| c.snapshot.command.as_deref() == Some(command))
    }

    /// 原产品作用域内的稳定目标标识。
    pub fn target(&self) -> &str {
        self.goal.target()
    }
    fn marker(&mut self, command: &str) {
        let mut s = self.goal.next(command);
        s.candidate = None;
        s.reviewer = None;
        self.goal.history.push(s);
    }
    // log 包含序号 0。追加后的变更数恰为当前 log.len()。
    fn room(&self, action: &Action) -> Result<(), Error> {
        let now = self.current();
        let reserved = match action {
            Action::Assign { .. } => 2,
            Action::Record(_) => 0,
            Action::Activate(_) => 1,
            _ => now
                .pending
                .as_ref()
                .map_or(0, |p| if p.started.is_none() { 2 } else { 1 }),
        };
        if self.log.len() + reserved > LIMIT {
            return Err(Error::Capacity);
        }
        if !matches!(
            action,
            Action::Pause
                | Action::Edit(Change::Revise { .. })
                | Action::Activate(_)
                | Action::Record(_)
        ) {
            if now.used >= now.limit {
                return Err(Error::Budget);
            }
            if now.pending.is_some() || now.paused && !matches!(action, Action::Resume) {
                return Err(Error::Phase);
            }
        }
        Ok(())
    }

    /// 唯一写入口。原命令、原版本、原参数的重取只返回历史版本。
    /// 每次调用前宿主须核权并独占目标与账本。Assign 即使返回成功，
    /// 也必须先核实 outcome 与 pending.started。Start 回调展开后保持隔离。
    /// 仅用新目标命令 Activate 恢复同一受理。若证据不足则继续隔离。
    pub fn apply<R: Policy>(
        &mut self,
        command: &str,
        expected: &Version,
        action: Action,
        ledger: &mut Ledger,
        src: &Evidence<R>,
    ) -> Result<Version, Error> {
        if !id(command) {
            return Err(Error::Invalid);
        }
        let current = &self.current().snapshot.version;
        if !Arc::ptr_eq(&expected.owner, &current.owner)
            || !Arc::ptr_eq(&self.ledger, ledger.binding().1)
            || !Arc::ptr_eq(&self.evidence, &src.identity)
        {
            return Err(Error::Foreign);
        }
        if let Some(old) = self.find(command) {
            if old.snapshot.version.sequence() != expected.sequence() + 1
                || old.action.as_deref() != Some(&action)
            {
                return Err(Error::Conflict);
            }
            return Ok(old.snapshot.version.clone());
        }
        if expected != current {
            return Err(Error::Stale);
        }
        self.room(&action)?;
        // 先留一个连续位置，再进入受理。Goal 存档的内层 Arc 仍可共享。
        self.log.reserve(1);
        let mut next = self.current().clone();
        next.approval = None;
        match &action {
            Action::Pause => {
                if next.paused {
                    return Err(Error::Phase);
                }
                next.paused = true;
                self.marker(command);
            }
            Action::Resume => {
                if !next.paused {
                    return Err(Error::Phase);
                }
                next.approval = Some(self.confirm(ledger, src, &action)?);
                next.paused = false;
                self.marker(command);
            }
            Action::Edit(change) => {
                if let Change::Prepare { route, reason } = change {
                    if !super::changes::text(reason, 2048) || !route.valid() {
                        return Err(Error::Invalid);
                    }
                    if !Arc::ptr_eq(&route.basis.owner, &expected.owner) {
                        return Err(Error::Foreign);
                    }
                    if &route.basis != expected {
                        return Err(Error::Stale);
                    }
                    next.approval = Some(self.confirm(ledger, src, &action)?);
                }
                self.goal.edit_current(command, expected, change)?;
            }
            Action::Assign { input, start } => {
                self.validate_assignment(input, start, ledger)?;
                next.approval = Some(self.confirm(ledger, src, &action)?);
                let disposition = self.goal.assign_current(command, input, ledger)?;
                next.used += 1;
                next.paused = next.used == next.limit;
                if let Disposition::Admitted(admission) = disposition {
                    next.pending = Some(Pending {
                        assigned: self.goal.current().version.clone(),
                        admission,
                        started: None,
                        issue: None,
                    });
                }
            }
            Action::Activate(start) => {
                self.recover(&mut next, start, ledger, src)?;
                self.marker(command);
            }
            Action::Record(t) => {
                next.previous = Some(self.record(t, ledger, src)?);
                next.pending = None;
                self.marker(command);
            }
        }
        next.action = Some(Arc::new(action.clone()));
        next.snapshot = self.goal.current().clone();
        let v = next.snapshot.version.clone();
        // 受理和已用额度先与内部 Goal 对齐。Start 可调用产品代码，
        // 展开时保留原 command、admission 和隔离，不能再使用旧确认。
        let slot = self.log.len();
        self.log.push(next);
        if let Action::Assign { start, .. } = &action
            && let Some(pending) = &mut self.log[slot].pending
        {
            match admission::activate(&pending.admission, start, ledger, src) {
                Ok(started) => pending.started = Some(started),
                Err(issue) => pending.issue = Some(issue),
            }
        }
        Ok(v)
    }
}

#[cfg(test)]
mod tests;
