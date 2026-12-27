#[path = "../recipient.rs"]
mod host;
use host::{Host, Result};
use loushang::production::transcript::{Format, prepare};
use std::{
    fs,
    io::{self, Write},
};

fn main() -> Result<()> {
    let host = Host::new()?;
    host.record("检查本地草稿")?;
    let folder = host.folder()?;
    let draft = prepare(&host.view()?, Format::JsonLines, &folder, &host)?;
    let name = draft.name();
    let count = draft.revision();
    let data = draft.text().to_owned();
    verify(&data, count)?;
    host.release.set(Some(Format::JsonLines));
    draft.publish(&host.view()?)?;
    report(&host, name, count, &data)
}

fn report(host: &Host, name: &str, count: u64, data: &str) -> Result<()> {
    if fs::read_to_string(host.out.path().join(name))? != data {
        return Err("请核实原目录".into());
    }
    writeln!(
        io::stdout().lock(),
        "已在临时目录保存 {name}，{count} 条活动，执行结果未知。"
    )?;
    Ok(())
}

fn verify(data: &str, count: u64) -> Result<()> {
    // 在合成任务中检查摘要。实际使用时须先让操作者核对完整内容和接收者。
    let head: serde_json::Value = serde_json::from_str(data.lines().next().ok_or("缺少说明")?)?;
    if head["state"] != "unresolved" || head["revision"] != count {
        return Err("状态未核实".into());
    }
    Ok(())
}
