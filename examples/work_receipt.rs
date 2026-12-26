//! 从固定受理截点核实工作身份，重开只需独立确认位置和帧内容。
use loushang::harnesswork::{rebuild::Readback, *};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let work = WorkId {
        scope: Scope {
            product: "translation".into(),
            workspace: "manual".into(),
        },
        id: "review-51".into(),
    };
    let mut ledger = Ledger::new(work.scope.clone())?;
    let _original_id = ledger.archive_id();
    let accepted = ledger.accept(Admission {
        operation: "submit-51".into(),
        work: work.clone(),
        target: "manual-cn".into(),
        revision: 7,
        batch: "appendix".into(),
        method: "glossary".into(),
        method_revision: 3,
        binding: "proof-7".into(),
        steps: vec![Step {
            id: "review".into(),
            role: "editor".into(),
        }],
        origins: vec![Origin {
            store: "editorial".into(),
            session: "draft".into(),
            branch: "main".into(),
        }],
    })?;
    let frame = ledger.capture(&accepted)?;
    drop(ledger);
    // 这里用原宿主持有的确认信息模拟可信读取。落盘见 work_reopen。
    let copy = Readback::open(&frame.mark, &frame.bytes)?;
    let position = copy.find("submit-51").ok_or("待核实原受理")?;
    let view = copy.view()?;
    if position.work() != &work || position.sequence() != 0 || view.admission().revision != 7 {
        return Err("受理信息不一致".into());
    }
    println!(
        "原工作已受理，对应要求修订 {}，本截点没有检查报告。",
        view.admission().revision
    );
    Ok(())
}
