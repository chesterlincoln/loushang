//! 在宿主刚分配的私有目录内建一份示例会话，重开核实原操作。
use loushang::harness::{Binding, SessionDirectory};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args_os().nth(1).ok_or("请指定新分配的私有目录")?;
    let dir = SessionDirectory::scan(std::path::Path::new(&root))?;
    if !dir.ids().is_empty() {
        return Err("已有会话，停止演练".into());
    }
    let binding = Binding {
        session: "books".into(),
        product: "desk".into(),
        workspace: "local".into(),
        model: "offline".into(),
    };
    let mut session = dir.create(binding.clone())?;
    session.rename("order", 0, "库存复核")?;
    drop(session);
    let fresh = SessionDirectory::scan(std::path::Path::new(&root))?;
    let selected = fresh.summary("books")?;
    let stored = fresh.preview(&selected)?;
    if stored.title() != Some("库存复核")
        || stored.rename_sequence(&binding, "order", 0, "库存复核")? != Some(1)
    {
        return Err("原单未核实，勿重发".into());
    }
    let mut out = io::stdout().lock();
    writeln!(out, "已重开并核对命名操作 order")?;
    out.flush()?;
    Ok(())
}
