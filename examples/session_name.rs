use loushang::harness::{Binding, Error, Session, SessionDirectory};
use std::os::unix::fs::PermissionsExt;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "draft".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "offline".into(),
    };
    let mut s = Session::open(root.path(), binding.clone())?;
    let directory = SessionDirectory::scan(root.path())?;
    let selected = directory.summary("draft")?;
    let before = selected.revision();
    let first = s.rename("request-1", before, " 周报 ")?;
    match s.rename("request-2", before, "周报 · 复核") {
        Err(Error::Stale) => println!("会话已更新，请刷新后再改名"),
        Err(err) => return Err(err.into()),
        Ok(_) => return Err("不应覆盖其他变更".into()),
    }
    drop(s);
    let current = directory.summary("draft")?;
    let snapshot = directory.preview(&current)?;
    let entry = snapshot.find("request-1").ok_or("提交暂未确认")?;
    assert_eq!(first.sequence, entry.sequence);
    assert_eq!(
        entry.action,
        loushang::harness::Action::Rename {
            expected: before,
            name: "周报".into()
        }
    );
    assert_eq!(snapshot.binding(), &binding);
    println!(
        "{} 仍使用原会话标识 {}",
        snapshot.title().unwrap_or("未命名"),
        binding.session
    );
    Ok(())
}
