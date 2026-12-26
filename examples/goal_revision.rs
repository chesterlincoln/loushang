//! 修改验收条件后，旧窗口送来的确认必须失效。
mod goal_support;
use loushang::harnesswork::{Scope, goal::*};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let scope = Scope {
        product: "commerce".into(),
        workspace: "order-service".into(),
    };
    let request = Request {
        text: "订单 CSV 的备注列须保留原格式".into(),
        requirements: vec![Requirement {
            id: "memo".into(),
            text: "支持嵌入引号".into(),
            acceptance: "双引号可无损读回".into(),
        }],
    };
    let mut goal = Goal::new(scope, "memo-format", request)?;
    let method = goal_support::plan()?;
    let first = goal.current().version.clone();
    let previous = goal_support::project(&method, &first)?;
    let proposed = goal.edit(
        "draft",
        &first,
        Change::Prepare {
            route: previous.clone(),
            reason: "先验证引号".into(),
        },
    )?;

    let mut changed = goal.current().request.as_ref().clone();
    changed.requirements[0]
        .acceptance
        .push_str("，换行也要保留在同一字段");
    let revised = goal.edit(
        "edit",
        &proposed,
        Change::Revise {
            request: changed,
            reason: "财务另有多行备注样本".into(),
        },
    )?;
    match goal.edit(
        "late",
        &proposed,
        Change::Confirm {
            current: previous,
            reviewer: "finance-owner".into(),
        },
    ) {
        Err(Error::Stale) => println!("旧窗口已失效，请复核新条件"),
        _ => return Err("未识别过期确认".into()),
    }
    let mut route = goal_support::project(&method, &revised)?;
    route.context = "project-inputs-13".into();
    goal.edit(
        "refresh",
        &revised,
        Change::Prepare {
            route,
            reason: "按补充样本重新准备".into(),
        },
    )?;
    for s in goal.history().iter().filter(|s| s.candidate.is_some()) {
        println!(
            "要求修订 {}，{}",
            s.revision, s.request.requirements[0].acceptance
        );
    }
    println!("等待重新确认，未分配工作");
    Ok(())
}
