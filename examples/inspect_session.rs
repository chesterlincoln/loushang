//! The writer lost an acknowledgement. Inspect without interrupting its work.
use loushang::harness::{Action, Binding, Error, Session, State};
use std::os::unix::fs::PermissionsExt;

fn main() -> Result<(), Error> {
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|_| Error::Io)?;
    let binding = Binding {
        session: "draft".into(),
        product: "notes".into(),
        workspace: "personal".into(),
        model: "offline".into(),
    };
    let mut writer = Session::open(home.path(), binding.clone())?;
    let request = Action::Begin {
        prompt: "整理周报".into(),
    };
    writer.apply("weekly", request.clone())?;

    let Some(view) = Session::inspect(home.path(), &binding)? else {
        println!("尚未发现记录，保留原请求等待核对");
        return Ok(());
    };
    match view.find("weekly") {
        Some(entry) if entry.action == request => println!("已记录请求，序号 {}", entry.sequence),
        Some(_) => return Err(Error::Conflict),
        None => {
            println!("此版本未见请求，先向写者核实");
            return Ok(());
        }
    }
    assert_eq!(view.state(), &State::Running);
    // 模拟写者另有操作。查看本身无需中断或恢复会话。
    writer.apply("stop", Action::Interrupt)?;
    let current = Session::inspect(home.path(), &binding)?.ok_or(Error::Stale)?;
    println!(
        "从版本 {} 新增 {} 条记录",
        view.revision(),
        current.since(view.revision())?.len()
    );
    Ok(())
}
