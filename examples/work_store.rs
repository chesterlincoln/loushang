//! 已授权的原宿主先准备新工作，只确认受理，不派发。
#[cfg(target_os = "linux")]
mod work_custody_support;
#[cfg(target_os = "linux")]
use loushang::harnesswork::{
    Ledger,
    custody::{Ack, Journal, Key, load},
};
#[cfg(target_os = "linux")]
use work_custody_support::*;
#[cfg(target_os = "linux")]
fn main() -> Result<()> {
    let (_root, data, control) = locations()?;
    let plan = inventory();
    let mut book = Ledger::new(plan.work.scope.clone())?;
    // 产品关联记录应在创建保管前独立持有 key、受理意图及位置。
    let key = Key {
        ledger: book.archive_id(),
        work: plan.work.clone(),
    };
    let mut writer = Journal::reserve(&mut book, &key, &data, &control)?;
    let receipt = book.accept(plan)?;
    // 错误立即停止。真实宿主还要保留工作及未知责任，核实原位置。
    let Ack::Stored(mark) = writer.append(&book, &receipt)? else {
        return Err("首次受理已存在".into());
    };
    assert_eq!(writer.append(&book, &receipt)?, Ack::Known(mark.clone()));
    drop(writer);
    let saved = load(&key, Some(&mark), &data, &control)?;
    assert_eq!(saved.mark(), &mark);
    assert_eq!(saved.find("accept").map(|r| r.sequence()), Some(0));
    println!("盘点批次已受理，重复查询未增加工作记录。");
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("本示例仅支持 Linux 本机保管。");
}
