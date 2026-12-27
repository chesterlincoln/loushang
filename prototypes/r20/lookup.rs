use loushang::harness::{Binding, SessionDirectory};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let original = Binding {
        session: "notes".into(),
        product: "work".into(),
        workspace: "east".into(),
        model: "offline".into(),
    };
    submit(home.path(), &original)?;
    rename_again(home.path(), &original)?;
    lookup(home.path(), &original)?;
    home.close()?;
    Ok(())
}

fn submit(home: &Path, original: &Binding) -> Result<()> {
    let directory = SessionDirectory::scan(home)?;
    let mut writer = directory.create(original.clone())?;
    // 模拟提交后断开。重连时手里只有原请求。
    writer.rename("first", 0, " 月报 ")?;
    Ok(())
}

fn rename_again(home: &Path, original: &Binding) -> Result<()> {
    let directory = SessionDirectory::scan(home)?;
    let row = directory.summary(&original.session)?;
    let selection = directory.prepare_resume(&row)?;
    if selection.snapshot().binding() != original {
        return Err("会话已变更".into());
    }
    let mut second = selection.resume()?;
    second.rename("next", row.revision(), "复核中")?;
    Ok(())
}

fn lookup(home: &Path, original: &Binding) -> Result<()> {
    // 确认来源和权限后，用同一快照核对原操作和现在的标题。
    let directory = SessionDirectory::scan(home)?;
    let row = directory.summary(&original.session)?;
    let view = directory.preview(&row)?;
    let Some(position) = view.rename_sequence(original, "first", 0, "月报")? else {
        return Err("此版尚未见原提交，请保留原编号".into());
    };
    let title = view.title().ok_or("缺少名称")?;
    writeln!(
        io::stdout().lock(),
        "原改名在第 {position} 条，当前标题 {title:?}"
    )?;
    Ok(())
}
