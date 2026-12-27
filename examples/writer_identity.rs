//! Simulate a local archive moving live storage aside without notifying the writer.
use loushang::harness::{Action, Binding, Error, Session};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let live = home.path().join("active");
    fs::create_dir(&live)?;
    fs::set_permissions(&live, fs::Permissions::from_mode(0o700))?;
    let binding = Binding {
        session: "draft".into(),
        workspace: "local".into(),
        product: "notes".into(),
        model: "offline".into(),
    };
    let mut writer = Session::open(&live, binding.clone())?;
    let archive = home.path().join("archived");
    fs::rename(&live, &archive)?;
    let mut out = io::stdout().lock();
    match writer.apply(
        "start",
        Action::Begin {
            prompt: "整理摘要".into(),
        },
    ) {
        Err(Error::Io) => writeln!(out, "保存未确认，停止调度并核实存储")?,
        Err(other) => return Err(other.into()),
        Ok(_) => return Err("失效的写者仍然确认提交".into()),
    }
    drop(writer);
    // 归档位置在演练中已知。未见记录不代表没有外部效果，命中也应比较完整请求。
    let view = Session::inspect(archive, &binding)?.ok_or(Error::Stale)?;
    if view.find("start").is_some() {
        return Err("归档中出现了预期之外的请求，请核对原始记录".into());
    }
    writeln!(out, "归档中未见这次请求。")?;
    Ok(())
}
