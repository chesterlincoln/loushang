//! Preview a local, redacted activity timeline. Nothing is published.
use loushang::{
    harness::{Action, Binding, Session},
    production::transcript::{Format, export},
};
use std::os::unix::fs::PermissionsExt;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let b = Binding {
        session: "draft".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    };
    let mut s = Session::open(dir.path(), b.clone())?;
    s.apply(
        "request",
        Action::Begin {
            prompt: "未公开的借阅统计".into(),
        },
    )?;
    // Simulate an interrupted draft for this example only. Real exports
    // inspect the selected revision without recovering or stopping a writer.
    s.recover()?;
    let snapshot = Session::inspect(dir.path(), &b)?.ok_or("没有可核实的历史")?;
    // A host checks who can receive even the event sequence and status.
    let html = export(&snapshot, Format::Html)?;
    println!("可预览 {} 字节的脱敏网页，尚未保存", html.len());
    print!("{}", export(&snapshot, Format::JsonLines)?);
    Ok(())
}
