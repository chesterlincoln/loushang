//! Inspect a shift log after reopening it. No execution authority.
use loushang::harness::review_window::Reader;
use loushang::harness::{Action, Binding, Session, context::reduction::Cancellation};
use std::{fs, os::unix::fs::PermissionsExt};
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    if !dir.path().is_absolute() {
        return Err("需要稳定的绝对路径".into());
    }
    let binding = Binding {
        session: "morning".into(),
        workspace: "stock".into(),
        product: "editor".into(),
        model: "offline".into(),
    };
    let mut writer = Session::open(dir.path(), binding.clone())?;
    writer.apply(
        "begin",
        Action::Begin {
            prompt: "核对借阅".into(),
        },
    )?;
    writer.apply(
        "look",
        Action::Assistant {
            text: "查看记录".into(),
            calls: vec!["read".into()],
        },
    )?;
    writer.apply(
        "read",
        Action::Observe {
            call: "read".into(),
            content: "已归还".into(),
            failed: false,
        },
    )?;
    writer.apply(
        "finish",
        Action::Finish {
            success: true,
            reason: "checked".into(),
        },
    )?;
    writer.apply(
        "next",
        Action::Begin {
            prompt: "盘点余量".into(),
        },
    )?;
    drop(writer);
    let mut reader = Reader::new(dir.path(), binding);
    let draft = reader.prepare(2, &Cancellation::new()).await?;
    let view = reader.confirm(draft)?;
    let first = view.visible()?.first().ok_or("缺少当前记录")?;
    println!(
        "已折叠 {} 轮，共 {} 条。第 {} 条起保留原文。",
        view.fold().turns,
        view.fold().records,
        first.sequence
    );
    println!("原记录共 {} 条，本次仅读取。", view.original()?.len());
    reader.revoke();
    drop(view);
    dir.close()?;
    Ok(())
}
