#[path = "result_status/desk.rs"]
mod support;
use loushang::harnesswork::{Error, attempts::*, lifecycle::*};
use loushang::result_status::{Delivery, Inspection, read};
use support::{Desk, artifact};

fn main() -> Result<(), Error> {
    let desk = Desk::complete()?;
    let refresh = || read(&desk.ledger, &desk.head, &desk.src);
    let original = refresh()?;
    assert_eq!(original.delivery, Delivery::Confirmed);
    assert!(matches!(
        original.execution,
        Progress::Observed(
            _,
            Finding::Checked {
                verdict: Verdict::Passed,
                ..
            }
        )
    ));
    println!("分析已完成，独立检查通过，产品已确认该版交付。");
    *desk.src.reader().current.borrow_mut() = Ok(Artifact {
        version: "updated".into(),
        ..artifact()
    });
    let later = refresh()?;
    assert_eq!(later.head, original.head);
    assert_eq!(later.state.phase, Phase::Terminal(Outcome::Completed));
    assert_eq!(later.inspection, Inspection::Outdated);
    assert_eq!(later.delivery, Delivery::Withheld);
    println!("原工作已完成。当前版本已变，请重新检查，不能沿用原交付确认。");
    Ok(())
}
