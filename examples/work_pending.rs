//! 已有来源引用，仍需等原调用的收尾证明。
mod goal_support;
mod work_support;
use loushang::harnesswork::{Error, attempts::*};
use work_support::*;

fn main() -> Result<(), AnyError> {
    let (mut ledger, head, original) = admitted()?;
    let a = Attempt {
        operation: "patch-1".into(),
        step: "implement".into(),
        actor: "lin".into(),
        effect: "edit-1".into(),
        subject: None,
    };
    let intent = ledger.attempt(&head, a.clone(), &original)?;
    ledger.claim(&intent)?;
    let report = ledger.link_result(&intent, Finding::Failed(Failure::Execution), &original)?;
    // 交接已登记后原库暂不可核实。另一条普通记录推进了工作末尾。
    let predecessor = ledger.note(&report.link, "ordinary", "implement")?;
    original.reader().awaiting_confirmation.set(true);
    match ledger.report(&predecessor, report.clone(), &original) {
        Err(Error::Evidence(Issue::Unconfirmed)) => {
            println!("已有来源，尚无收尾证明。保留原尝试，不重新执行")
        }
        _ => return Err("无法确认待核实状态".into()),
    }
    // 稍后原执行者提供已结算的失败结果。复核同一个操作，不能重新启动。
    original.reader().awaiting_confirmation.set(false);
    ledger.report(&predecessor, report.clone(), &original)?;
    // 模拟提交成功后未收到回执，按原参数查询，不重复启动。
    let settled = ledger.report(&predecessor, report.clone(), &original)?;
    if ledger.find(&report.operation) != Some(settled.clone()) {
        return Err("须回查原账本".into());
    }
    if let Progress::Observed(receipt, Finding::Failed(reason)) =
        ledger.inspect(&settled, &original)?
    {
        println!(
            "已核实原尝试失败 {reason:?}，详见工作位置 {}",
            receipt.sequence()
        );
    } else {
        return Err("原处置核实不符".into());
    }
    Ok(())
}
