//! 在宿主刚分配的私有目录内建一份示例会话，重开核实原操作。
use loushang::harness::{Binding, SessionDirectory};
use std::{
    io::{self, Write},
    path::Path,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args_os().nth(1).ok_or("请指定新分配的私有目录")?;
    exercise(Path::new(&root))
        .map_err(|e| format!("{e}。请核对原目录中的 books 和命名操作 order，勿重发"))?;
    let mut out = io::stdout().lock();
    writeln!(out, "已重开并核对命名操作 order")
        .and_then(|()| out.flush())
        .map_err(|e| format!("命名操作 order 已核实，回执输出失败，勿重发。{e}"))?;
    Ok(())
}

fn exercise(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let dir = SessionDirectory::scan(root)?;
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
    verify(root, &binding)
}

fn verify(root: &Path, binding: &Binding) -> Result<(), Box<dyn std::error::Error>> {
    let fresh = SessionDirectory::scan(root)?;
    let selected = fresh.summary("books")?;
    let stored = fresh.preview(&selected)?;
    if stored.title() != Some("库存复核") {
        return Err("会话标题不符".into());
    }
    if stored.rename_sequence(binding, "order", 0, "库存复核")? != Some(1) {
        return Err("原单未核实".into());
    }
    Ok(())
}
