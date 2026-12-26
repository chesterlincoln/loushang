//! 原型历史样本和固定原库仅用于教学，两次取样均为只读。
mod work_rebuild_support;
use loushang::harnesswork::{
    lifecycle::{Outcome, Phase},
    rebuild::{Fault, Readback},
};
use work_rebuild_support::{HISTORY, Sample, inventory, trusted_mark};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let history = Readback::open(&trusted_mark(), HISTORY)?;
    let snapshot = history.view()?;
    if snapshot.lifecycle().phase != Phase::Terminal(Outcome::Completed) {
        return Err("原工作未完成".into());
    }
    let first = history.audit(&Sample(inventory("r2")))?;
    if first.material != Some(inventory("r2")) {
        return Err("原检查材料不符".into());
    }
    println!(
        "工作截至序号 {} 曾完成，第一轮核对 {} 份原报告，产物 r2 匹配。",
        history.mark().sequence,
        first.reports
    );
    // 重新核权，在同一原库取得新的稳定截点。不可把上一轮成功直接复用。
    match history.audit(&Sample(inventory("r3"))) {
        Err(Fault::Outdated) => {
            println!("工作历史仍为完成，当前产物已换版。旧检查不适用于新版本。")
        }
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("未识别产物换版".into()),
    }
    Ok(())
}
