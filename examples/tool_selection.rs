//! 在只读资料库会话中仅选工具，再从过期界面恢复。
use loushang::harness::tools::{Change, Error, Registration, Selection, View};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut session = Selection::new(&["read", "write"])?;
    let tools = ["read", "list", "write"].map(|name| Registration {
        name: name.into(),
        source: "library".into(),
        allowed: name != "write",
    });
    let original = session.publish(&session.view(), &tools)?;
    let mut out = io::stdout().lock();
    writeln!(out, "资料库允许使用 {}", original.allowed().join("、"))?;

    let picked = session.edit(&original, Change::Only(&["list", "write"]))?;
    writeln!(
        out,
        "仅选 {}，已启用 {}",
        picked.requested().join("、"),
        picked.active().join("、")
    )?;

    restore(&mut session, &original, &mut out)?;
    Ok(out.flush()?)
}

// 另一端仍停在原视图。先展示最新选择，不能用旧状态覆盖。
fn restore(
    session: &mut Selection,
    original: &View,
    out: &mut impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    match session.edit(original, Change::ResetAll) {
        Err(Error::Stale) => writeln!(out, "选择已更新，旧视图未能复位")?,
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("旧视图意外覆盖了当前选择".into()),
    }
    let current = session.view();
    writeln!(out, "当前启用 {}", current.active().join("、"))?;

    // 持有完整视图的用户已重新确认复位。
    let reset = session.edit(&current, Change::ResetAll)?;
    writeln!(
        out,
        "复位后启用 {}，write 仍受只读策略限制",
        reset.active().join("、")
    )?;
    Ok(())
}
