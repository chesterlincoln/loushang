//! 合成订单任务。实际产品应向已授权的用户展示原文和完整方法，等待真实选择与确认。
mod goal_support;
use loushang::harnesswork::{Ledger, Scope, View, WorkId, goal::*};
use std::collections::BTreeMap;

fn display(goal: &Goal) -> Result<(), &'static str> {
    let s = goal.current();
    let c = s.candidate.as_ref().ok_or("没有候选")?;
    println!(
        "候选 {}，要求修订 {}，本批 {:?}，剩余 {:?}",
        c.number, c.revision, c.selected, c.remaining
    );
    for id in &c.selected {
        let r = s
            .request
            .requirements
            .iter()
            .find(|r| &r.id == id)
            .ok_or("要求缺失")?;
        println!("  {}，验收时{}", r.text, r.acceptance);
    }
    for t in &c.route.tasks {
        println!("  {} 负责{}，需 {}", t.step.role, t.action, t.evidence);
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope {
        product: "commerce".into(),
        workspace: "order-service".into(),
    };
    let request = Request {
        text: "财务系统重读订单 CSV 时，名称乱码、备注错列，空结果也缺表头。".into(),
        requirements: [
            ("encoding", "保留中文名称", "导出后读回的名称与输入一致"),
            (
                "quotes",
                "转义带逗号的备注",
                "带逗号和引号的备注读回仍为同一个字段",
            ),
            ("empty", "保留空结果表头", "零订单时只有一行合法列名"),
        ]
        .map(|(id, text, acceptance)| Requirement {
            id: id.into(),
            text: text.into(),
            acceptance: acceptance.into(),
        })
        .to_vec(),
    };
    let mut goal = Goal::new(scope.clone(), "fix-orders", request)?;
    let basis = goal.current().version.clone();
    let plan = goal_support::plan()?;
    // 合成数据直接展示。生产界面应先核权并安全渲染原文。
    println!("需求 {}", goal.current().request.text);
    println!(
        "所用方法 {}，{}",
        plan.definition().id,
        plan.definition().purpose
    );
    for stage in plan.stages() {
        println!(
            "  {} 约束 {:?}，产物 {:?}，全部检查条件 {:?}",
            stage.id, stage.constraints, stage.outputs, stage.gates
        );
    }
    // 此例的产品目录和材料固定。每次都按原准备版本取相应投影。
    let current = || goal_support::project(&plan, &basis);
    let proposed = goal.edit(
        "suggest",
        &basis,
        Change::Prepare {
            route: current()?,
            reason: "按财务反馈顺序提议".into(),
        },
    )?;
    display(&goal)?;
    let chosen = goal.edit(
        "select",
        &proposed,
        Change::Adjust {
            current: current()?,
            selected: vec!["quotes".into(), "empty".into()],
            reason: "先修会阻断自动导入的两种格式错误".into(),
        },
    )?;
    display(&goal)?;
    // 合成的用户确认只针对调整后的版本。
    let approved = goal.edit(
        "approve",
        &chosen,
        Change::Confirm {
            current: current()?,
            reviewer: "finance-owner".into(),
        },
    )?;

    let bindings = BTreeMap::from([(
        "frozen-9",
        (
            goal.target().to_owned(),
            goal.current().clone(),
            plan.clone(),
        ),
    )]);
    let mut ledger = Ledger::new(scope.clone())?;
    let input = Assignment {
        current: current()?,
        work: WorkId {
            scope,
            id: "orders-76".into(),
        },
        operation: "admit-22".into(),
        batch: "batch-1".into(),
        binding: "frozen-9".into(),
    };
    let outcome = match goal.assign("submit", &approved, input, &mut ledger) {
        Err(Error::Unverified) => return Err("停止分配，应回查原账本核实受理".into()),
        other => other?,
    };
    let receipt = match outcome {
        Disposition::Admitted(r) => r,
        Disposition::Refused(e) => {
            eprintln!("账本拒绝，本候选已耗用。须重新准备、确认，并使用全新分配标识");
            return Err(e.into());
        }
        _ => return Err("须重新核实工作状态".into()),
    };
    let view = View::replay(&receipt, ledger.history(receipt.work())?)?;
    let a = view.admission();
    let (target, snapshot, method) = bindings.get(a.binding.as_str()).ok_or("快照缺失")?;
    if target != &a.target
        || snapshot.version != approved
        || snapshot.revision != a.revision
        || method.definition().revision != a.method_revision
        || method.definition().id != a.method
    {
        return Err("原确认与受理信息不一致".into());
    }
    println!(
        "{} 的 {} 已受理为工作 {}，要求修订 {}，方法修订 {}，尚未执行",
        a.target, a.batch, a.work.id, a.revision, a.method_revision
    );
    Ok(())
}
