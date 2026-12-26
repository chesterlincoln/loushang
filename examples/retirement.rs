//! Private fixture only. A real host must check ownership, retention policy,
//! outstanding work, explicit consent, and persist the request before retiring.
use loushang::harness::{Binding, Error, SessionDirectory};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let mut writer = SessionDirectory::scan(root.path())?.create(Binding {
        session: "draft".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    })?;
    let mark = writer.create_inputs()?.checkpoint();
    writer.rename("name", 0, "待清理的草稿")?;
    let writer_binding = writer.binding().clone();
    drop(writer);
    let source = SessionDirectory::scan(root.path())?;
    let item = source.summary("draft")?;
    let view = source.preview(&item)?;
    if view.binding() != &writer_binding || view.title() != Some("待清理的草稿") {
        return Err("请重新选择并核对来源及完整内容".into());
    }
    drop(view);
    let revision = item.revision();
    let selection = item.retirement_key(Some(&mark));
    // Simulate a confirmed request whose acknowledgement goes missing.
    let operation = "remove-draft";
    match source.retire(&item, operation, Some(&mark)) {
        Ok(_) | Err(Error::Io) => (),
        Err(e) => return Err(e.into()),
    }
    // Reconfirm that this is the original authorized private source.
    // The fixture owns and retains the directory for this entire example.
    let now = SessionDirectory::scan(root.path())?;
    let receipt = now.retirement("draft")?.ok_or("回执未知，保留原请求")?;
    if receipt.selection != selection
        || receipt.revision != revision
        || receipt.operation != operation
    {
        return Err("清理依据不符，停止".into());
    }
    let confirmed = now.finish_retirement(&receipt)?;
    if confirmed.remaining_inputs {
        return Err("仍需核对队列".into());
    }
    println!("原会话的正文和队列已清理，保留标识和回执。独立副本另行处理。");
    Ok(())
}
