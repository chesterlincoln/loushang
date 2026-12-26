//! A trusted host must check control rights separately before each takeover.
use loushang::harness::{Binding, Error, SessionDirectory};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let expected = Binding {
        session: "draft".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    };
    let current = SessionDirectory::scan(root.path())?.create(expected.clone())?;
    let source = SessionDirectory::scan(root.path())?;
    let item = source.summary("draft")?;
    match source.prepare_resume(&item)?.resume() {
        Err(Error::Busy) => println!("当前占用，请稍后重新核对"),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("出现第二写者".into()),
    }
    drop(current);
    // After checking the version and control rights again, take ownership.
    let selection = source.prepare_resume(&item)?;
    if selection.snapshot().binding() != &expected {
        return Err("绑定不一致，请重新选择并核实权限".into());
    }
    let _writer = selection.resume()?;
    println!("已核实原版本并接管，未发起任何任务");
    Ok(())
}
