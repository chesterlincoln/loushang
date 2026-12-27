use r18::*;
use std::io::{self, Write};

fn show(project: &'static str, damaged: bool, text: &str) -> io::Result<()> {
    // 受信宿主将本次观察限定在一个获准来源。两个项目使用相同的会话 ID。
    let scope = Scope {
        product: "coding",
        project,
        source: project,
    };
    let grant = Grant {
        scope,
        viewer: "local",
        generation: 1,
        target: "report",
    };
    let entries = [
        Entry::Begin(text),
        Entry::Other,
        Entry::Committed("补上日期"),
    ];
    let items = [
        Ok(Record {
            product: scope.product,
            project,
            id: "a",
            title: Some("月报"),
            version: 1,
            visibility: Visibility::Inputs,
            entries: &entries,
        }),
        Err(Error::Corrupt),
    ];
    let host = Host {
        current: Some(grant),
        observed_for: grant,
        items: Ok(if damaged { &items } else { &items[..1] }),
    };

    let view = host
        .list(scope)
        .map_err(|_| io::Error::other("来源不可用，请核对登记和权限"))?;
    let mut out = io::stdout().lock();
    for row in view.rows() {
        writeln!(
            out,
            "{project}/{} {:?}",
            row.id(),
            row.title().unwrap_or("未命名")
        )?;
    }
    if !view.gaps().is_empty() {
        if view.gaps().contains(&Error::Corrupt) {
            writeln!(out, "记录损坏。")?;
        }
        writeln!(out, "扫描不完整，核实后重新选择。")?;
        return out.flush();
    }
    // 模拟用户按项目和完整 ID 明确选定。仅显示下一个获准文本。
    let selected = "a";
    let row = view
        .rows()
        .iter()
        .find(|row| row.id() == selected && row.state() == State::Readable)
        .ok_or_else(|| io::Error::other("未找到可回看的会话，请重新选择"))?;
    let mut inputs = row
        .preview(&host, selected)
        .map_err(|_| io::Error::other("无法核实输入，请刷新后重选"))?;
    while let Some((position, text)) = inputs.next_back() {
        writeln!(out, "第 {position} 条记录 {text:?}")?;
    }
    out.flush()
}

fn main() -> io::Result<()> {
    show("east", true, "东区")?;
    show("west", false, "西区")?;
    show("east", false, "东区")
}
