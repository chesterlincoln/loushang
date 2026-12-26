//! 同一宿主隔离一份已受理、暂时无法启用的工作。
//! 使用固定的合成产品、权限和方法。演示恢复后显式取消，不派发实际任务。
mod goal_support;
use loushang::harnesswork::{
    attempts::{Artifact, Evidence, Issue, Proof, Reader},
    goal::{self, series::*},
    lifecycle::{self, Action as Work, Certificate, Command, Decision, Supervisor},
    *,
};
use std::cell::Cell;
type Any = Box<dyn std::error::Error>;

struct Owner {
    work: WorkId,
    ready: Cell<bool>,
    checks: Cell<usize>,
    cancelled: Cell<bool>,
}

impl Reader for Owner {
    // 本工作没有派发过尝试，不可能有真实报告。
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        Err(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for Owner {
    fn certify(&self, head: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if c.actor != "lead" || head.work() != &self.work {
            return Err(Issue::Denied);
        }
        let decision = match c.action {
            Work::Start if head.sequence() == 0 => {
                self.checks.set(self.checks.get() + 1);
                if !self.ready.get() {
                    return Err(Issue::Busy);
                }
                Decision::Ready
            }
            Work::Close if self.cancelled.get() => Decision::CancelSettled,
            _ => return Err(Issue::Unconfirmed),
        };
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            decision,
            id: format!("checked-{}", c.operation),
        })
    }
}
impl Policy for Owner {
    fn confirm(&self, state: &Checkpoint, a: &Action) -> Result<Approval, Issue> {
        let route = match a {
            Action::Edit(goal::Change::Prepare { route, .. }) => route,
            Action::Assign { input, .. }
                if input.work == self.work
                    && state.snapshot.reviewer.as_deref() == Some("finance") =>
            {
                &input.current
            }
            _ => return Err(Issue::Denied),
        };
        let plan = goal_support::plan().map_err(|_| Issue::Corrupt)?;
        if goal_support::project(&plan, &route.basis).map_err(|_| Issue::Corrupt)? != *route {
            return Err(Issue::Denied);
        }
        Ok(Approval {
            basis: state.snapshot.version.clone(),
            id: format!("policy-{}", state.snapshot.version.sequence()),
            action: a.clone(),
            previous: None,
            feedback: None,
        })
    }
}

fn command(operation: &str, action: Work) -> Command {
    Command {
        operation: operation.into(),
        actor: "lead".into(),
        action,
    }
}

fn main() -> Result<(), Any> {
    // 不向其他调用方借出可写账本。原受理、证据入口、目标共同保留。
    let scope = Scope {
        product: "export".into(),
        workspace: "finance".into(),
    };
    let work = WorkId {
        scope: scope.clone(),
        id: "csv-1".into(),
    };
    let mut ledger = Ledger::new(scope)?;
    let source = Evidence::new(Owner {
        work: work.clone(),
        ready: Cell::new(false),
        checks: Cell::new(0),
        cancelled: Cell::new(false),
    });
    let request = goal::Request {
        text: "单列备注".into(),
        requirements: vec![goal::Requirement {
            id: "notes".into(),
            text: "备注保留逗号".into(),
            acceptance: "a,b 读回仍是一列".into(),
        }],
    };
    let mut goal = Series::new("export", request, 2, &ledger, &source)?;
    let basis = goal.current().snapshot.version.clone();
    let route = goal_support::project(&goal_support::plan()?, &basis)?;
    let proposal = goal.apply(
        "prepare",
        &basis,
        Action::Edit(goal::Change::Prepare {
            route: route.clone(),
            reason: "检查转义".into(),
        }),
        &mut ledger,
        &source,
    )?;
    let approved = goal.apply(
        "confirm",
        &proposal,
        Action::Edit(goal::Change::Confirm {
            current: route.clone(),
            reviewer: "finance".into(),
        }),
        &mut ledger,
        &source,
    )?;
    let action = Action::Assign {
        input: Box::new(goal::Assignment {
            current: route,
            work: work.clone(),
            operation: "accept".into(),
            batch: "csv-first".into(),
            binding: "order-v1".into(),
        }),
        start: command("first-start", Work::Start),
    };
    let assigned = goal.apply("assign", &approved, action.clone(), &mut ledger, &source)?;
    let snapshot = goal.find("assign").ok_or("须核实原命令")?;
    let pending = snapshot.pending.as_ref().ok_or("未受理，核对拒绝原因")?;
    match (&pending.started, pending.issue) {
        (None, Some(Error::Evidence(Issue::Busy))) => {
            println!("已受理，启用材料暂不可读，保持隔离")
        }
        (None, Some(_)) => return Err("启用失败，保留原决定核实".into()),
        (None, None) => return Err("启用回调无确定结果，须核实原状态".into()),
        (Some(_), _) => return Err("已启用，核对原进展，不能重复启用".into()),
    }
    // 模拟原持有者已核实材料恢复。重取相同命令不会重试 Start。
    source.reader().ready.set(true);
    assert_eq!(
        goal.apply("assign", &approved, action, &mut ledger, &source)?,
        assigned
    );
    assert_eq!(source.reader().checks.get(), 1);
    println!("原命令重取仍为已受理、未启用");
    // 重新核权、核对原受理仍为唯一记录后，以新目标命令明确恢复。
    if ledger.history(&work)?.last().map(Entry::receipt) != ledger.find("accept").as_ref() {
        return Err("原工作已经变化".into());
    }
    let version = goal.apply(
        "activate",
        &assigned,
        Action::Activate(command("retry-start", Work::Start)),
        &mut ledger,
        &source,
    )?;
    let start = goal
        .current()
        .pending
        .as_ref()
        .and_then(|p| p.started.as_ref())
        .ok_or("继续隔离")?;
    assert_eq!(source.reader().checks.get(), 2);
    println!("原工作已启用，已用 {} 批，尚未执行", goal.current().used);

    // 负责人决定停止。唯一宿主确认无派发、审批、子任务或待回收资源。
    let lifecycle::Change::Applied(cancel) =
        ledger.control(start, command("cancel", Work::Cancel), &source)?
    else {
        return Err("核实首次取消".into());
    };
    let view = View::replay(&cancel, ledger.history(&work)?)?;
    if !matches!(
        view.progress(),
        loushang::harnesswork::attempts::Progress::Idle
    ) {
        return Err("还有未确认的执行".into());
    }
    source.reader().cancelled.set(true);
    let lifecycle::Change::Applied(end) =
        ledger.control(&cancel, command("close", Work::Close), &source)?
    else {
        return Err("核实原终局".into());
    };
    goal.apply(
        "record",
        &version,
        Action::Record(end),
        &mut ledger,
        &source,
    )?;
    println!("已确认没有启动任务，显式取消并登记原工作终局");
    Ok(())
}
