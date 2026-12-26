use super::{Assignment, Disposition, Error, Goal, Ledger, Version, WorkError, id};
use crate::harnesswork::Admission;
use std::sync::Arc;

impl Goal {
    /// 登记首批意图并同步向原账本提交。受理只证明已登记，不证明执行。
    ///
    /// 宿主须保证唯一目标与唯一原账本，首次提交只能核对作用域。每次调用前
    /// 核实当前权限，新分配还须确保真实人工确认、额度、材料、方法和完整
    /// binding 仍有效，且没有在途或结果未知的旧工作。
    ///
    /// [`Disposition::Refused`] 已消耗候选，重新准备并确认后使用全新身份。
    /// 精确重试只重取原结果。[`Error::Unverified`] 时停止并回查，禁止补写。
    pub fn assign(
        &mut self,
        command: &str,
        expected: &Version,
        input: Assignment,
        ledger: &mut Ledger,
    ) -> Result<Disposition, Error> {
        if let Some(old) = self.prior(command, expected)? {
            if old.assignment.as_deref() != Some(&input) {
                return Err(Error::Conflict);
            }
            let outcome = old.outcome.as_ref().ok_or(Error::Unverified)?;
            if let Disposition::Admitted(r) = outcome
                && ledger.find(&input.operation).as_ref() != Some(r)
            {
                return Err(Error::Unverified);
            }
            return Ok(outcome.clone());
        }
        self.assign_current(command, &input, ledger)
    }

    // 单批与多批都已检查命令、当前版本和可用位置。共用意图及受理逻辑。
    pub(super) fn assign_current(
        &mut self,
        command: &str,
        input: &Assignment,
        ledger: &mut Ledger,
    ) -> Result<Disposition, Error> {
        let now = self.current();
        if now.reviewer.is_none() || now.outcome.is_some() {
            return Err(Error::Phase);
        }
        let route = &now.route(&input.current)?.route;
        if input.work.scope != self.scope
            || matches!(ledger.history(&input.work), Err(WorkError::Scope))
        {
            return Err(Error::Foreign);
        }
        if ![
            &input.work.id,
            &input.operation,
            &input.batch,
            &input.binding,
        ]
        .into_iter()
        .all(|s| id(s))
        {
            return Err(Error::Invalid);
        }
        if ledger.find(&input.operation).is_some()
            || self
                .history
                .iter()
                .filter_map(|s| s.assignment.as_ref())
                .any(|old| {
                    old.work == input.work
                        || old.batch == input.batch
                        || old.operation == input.operation
                        || old.binding == input.binding
                })
        {
            return Err(Error::Conflict);
        }
        let admission = Admission {
            operation: input.operation.clone(),
            work: input.work.clone(),
            target: self.target.clone(),
            revision: now.revision,
            batch: input.batch.clone(),
            method: route.method.clone(),
            method_revision: route.method_revision,
            binding: input.binding.clone(),
            steps: route.tasks.iter().map(|t| t.step.clone()).collect(),
            origins: route.origins.clone(),
        };
        let mut intent = self.next(command);
        intent.assignment = Some(Arc::new(input.clone()));
        // 此位置在独占访问中只追加一次，原账本同步返回后填入决定。
        let index = self.history.len();
        self.history.push(intent);
        let outcome = match ledger.accept(admission) {
            Ok(receipt) => Disposition::Admitted(receipt),
            Err(error) => Disposition::Refused(error),
        };
        self.history[index].outcome = Some(outcome.clone());
        Ok(outcome)
    }
}
