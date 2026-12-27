//! This disposable example deletes its directory on return. Real hosts retain
//! the original source and evidence even if read-only inspection fails.
//! An independent initializer on a new private source. A shared product host
//! must reserve names via SessionDirectory::create instead of guessing freshness.
use loushang::harness::{Binding, Error, Session, SessionDirectory};
use std::{io::Write, os::unix::fs::PermissionsExt};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "audit".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    };
    // We know the source and name are exclusively ours. Never use this to
    // bypass a failed selection or a missing checkpoint.
    let mut session = match Session::open(home.path(), binding.clone()) {
        Ok(session) => session,
        Err(error @ (Error::Stale | Error::Corrupt)) => {
            writeln!(
                std::io::stderr().lock(),
                "初始化失败（{error}），请保留原件并核实来源"
            )?;
            return Err(error.into());
        }
        Err(e) => return Err(e.into()),
    };
    let mark = session.create_inputs()?.checkpoint();
    let dir = SessionDirectory::scan(home.path())?;
    let first = dir.summary(&binding.session)?;
    drop(session);

    // The same trusted host retains its confirmed history and checkpoint.
    let selected = dir.prepare_resume(&first)?;
    if selected.snapshot().binding() != &binding || selected.snapshot().revision() != 0 {
        return Err("历史已更新".into());
    }
    let mut writer = selected.resume_at_inputs(&mark)?;
    if writer.inputs()?.checkpoint() != mark {
        return Err("队列已变化".into());
    }
    writeln!(std::io::stdout().lock(), "初始化已核实，尚无本地操作。")?;
    Ok(())
}
