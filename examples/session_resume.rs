//! A host may inspect a selection before deciding whether to acquire it.
use loushang::harness::{Action, Binding, Session, SessionDirectory, State};
use std::os::unix::fs::PermissionsExt;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "weekly".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "offline".into(),
    };
    let mut writer = Session::open(root.path(), binding.clone())?;
    let first = Action::Begin {
        prompt: "整理本周借阅统计".into(),
    };
    writer.apply("first", first.clone())?;
    drop(writer);
    let index = SessionDirectory::scan(root.path())?;
    let selected = index.summary("weekly")?;
    let plan = index.prepare_resume(&selected)?;
    let history = plan.snapshot();
    // This local fixture owns the account, product and workspace. A real host
    // must also recheck control, policy and the executor before takeover.
    if history.binding() != &binding
        || history.state() != &State::Running
        || history.find("first").map(|entry| &entry.action) != Some(&first)
    {
        return Err("原会话已变化，请重新选择".into());
    }
    // Busy or Stale requires a fresh selection. After an I/O error, first
    // inspect the log for an interruption, never open a replacement by name.
    let session = plan.resume()?;
    assert_eq!(session.state(), &State::Idle);
    assert_eq!(
        session.since(selected.revision())?[0].action,
        Action::Interrupt
    );
    println!("已找回原稿，上一轮已中断，等待新的输入");
    Ok(())
}
