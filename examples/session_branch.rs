//! A trusted host has authorized copying this private history.
use loushang::harness::{Action, Binding, ForkPoint, SessionDirectory};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let mut draft = SessionDirectory::scan(home.path())?.create(Binding {
        session: "draft".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    })?;
    draft.apply(
        "question",
        Action::Begin {
            prompt: "按借阅次数整理清单".into(),
        },
    )?;
    draft.apply(
        "answer",
        Action::Assistant {
            text: "先按月份分组".into(),
            calls: vec![],
        },
    )?;
    draft.apply(
        "done",
        Action::Finish {
            success: true,
            reason: "完成".into(),
        },
    )?;
    drop(draft);
    let source = SessionDirectory::scan(home.path())?;
    let item = source.summary("draft")?;
    let view = source.preview(&item)?;
    let answer = view
        .since(0)?
        .iter()
        .find(|e| matches!(e.action, Action::Assistant { .. }))
        .ok_or("找不到原回复")?;
    // The host records the allocation, intent and chosen point before forking.
    let mut branch = source.fork(&item, ForkPoint::Before(answer.sequence), "alternative")?;
    let copied = branch.ancestry().last().ok_or("缺少原点")?;
    println!(
        "原会话 {} 共 {} 条记录，从第 {} 条之后分支，本地还没有消息",
        copied.session(),
        copied.revision(),
        copied.entries().len()
    );
    branch.apply(
        "revised",
        Action::Begin {
            prompt: "改按书目分组".into(),
        },
    )?;
    Ok(())
}
