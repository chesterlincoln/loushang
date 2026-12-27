//! 图书馆的盘点终端失联，值班员要从备用终端接管未完成的清单。
//! 两端共用受信宿主。仅模拟本地会话，无输入队列、模型请求或工具执行。
use loushang::harness::{
    Action, Binding, Entry, Error, HistoryCheckpoint, ResumeSelection, Session, SessionDirectory,
    State,
};
use std::{
    fs::File,
    io::{Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};
type Demo<T = ()> = Result<T, Box<dyn std::error::Error>>;
const OP: &str = "missing-books";
const SHIFT: (&str, u64) = ("librarian", 1);

fn main() -> Demo {
    let private = || {
        tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
    };
    let root = private()?;
    let host = private()?;
    if let Err(error) = handoff(root.path(), host.path()) {
        preserve(root, host)?;
        return Err(error);
    }
    root.close()?;
    host.close()?;
    writeln!(
        std::io::stdout(),
        "模拟接管成功，上一轮已中断一次。清单尚未完成，未重发请求。临时记录已清理。"
    )?;
    Ok(())
}

fn preserve(root: tempfile::TempDir, host: tempfile::TempDir) -> std::io::Result<()> {
    // 先保留两处现场，再尝试提示受信值班员。目录可能没有完整记录。
    let original = root.keep();
    let evidence = host.keep();
    writeln!(
        std::io::stderr(),
        "盘点操作未确认，请停止写入。保留了会话目录 {} 与独立进度目录 {}。请核查来源、权限、原操作与进度，缺证据时不要重试。",
        original.display(),
        evidence.display()
    )
}

fn handoff(root: &Path, host: &Path) -> Demo {
    let binding = Binding {
        session: "stocktake".into(),
        product: "inventory".into(),
        workspace: "library".into(),
        model: "offline".into(),
    };
    let mut writer = SessionDirectory::scan(root)?.create(binding.clone())?;
    let known = start_list(root, &mut writer)?;
    save_progress(host, root, &binding, &known)?;
    check_exclusive(root, &binding, &known)?;
    // 原宿主收到退出通知，主动释放写权。备用端重新读取并核准。
    drop(writer);
    let saved = load_progress(host, root, &binding)?;
    resume_list(root, &binding, &saved)
}

fn check_exclusive(root: &Path, binding: &Binding, known: &HistoryCheckpoint) -> Demo {
    // 值班表和授权范围由宿主维护。本例只有一名在岗值班员。
    let on_duty = |requested: &Binding| requested == binding;
    let directory = SessionDirectory::scan(root)?;
    match approved(&directory, &binding.session, known, on_duty)?.resume() {
        Err(Error::Busy) => writeln!(
            std::io::stdout(),
            "原终端仍占用会话，保留原件，等待释放写权。"
        )?,
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("原写者仍在，接管本应被拒绝".into()),
    }

    Ok(())
}

fn resume_list(root: &Path, binding: &Binding, known: &HistoryCheckpoint) -> Demo {
    let on_duty = |requested: &Binding| requested == binding;
    let refreshed = SessionDirectory::scan(root)?;
    let resumed = approved(&refreshed, &binding.session, known, on_duty)?.resume()?;
    let [last] = resumed.since(known.revision())? else {
        return Err("接管后应当只新增一条中断记录".into());
    };
    if resumed.state() != &State::Idle || last.action != Action::Interrupt {
        return Err("中断记录与会话状态不符".into());
    }
    Ok(())
}

fn start_list(root: &Path, writer: &mut Session) -> Result<HistoryCheckpoint, Error> {
    let task = Action::Begin {
        prompt: "列出本周盘点中缺失的图书".into(),
    };
    let op = OP;
    let receipt = writer.apply(op, task.clone())?;
    let original = Session::inspect(root, writer.binding())?.ok_or(Error::Stale)?;
    let expected = Entry {
        sequence: receipt.sequence,
        op: op.into(),
        action: task,
    };
    if !receipt.fresh || !original.ancestry().is_empty() || original.since(0)? != [expected] {
        return Err(Error::Stale);
    }
    // 只为已知的第一条记录生成进度。失联后不能从待查的记录重新生成。
    original.history_checkpoint(receipt.sequence)
}

fn approved<'a>(
    directory: &'a SessionDirectory,
    session: &str,
    known: &HistoryCheckpoint,
    authorize: impl FnOnce(&Binding) -> bool,
) -> Result<ResumeSelection<'a>, Error> {
    let selection = directory.prepare_resume(&directory.summary(session)?)?;
    let view = selection.snapshot();
    if !view.since_checkpoint(known)?.is_empty() || view.state() != &State::Running {
        return Err(Error::Stale);
    }
    // 真实宿主还须查验当前账号、控制代次和执行器状态。
    if !authorize(view.binding()) {
        return Err(Error::Denied);
    }
    Ok(selection)
}

// 本例用独占的临时目录及固定班次。真实宿主须持久保管可信来源、账号和当前代次，
// 防止进度与记录一同回退。目录号只在这里的同机、同一生命周期内辅助核对。
fn source(root: &Path) -> std::io::Result<(u64, u64)> {
    let metadata = root.metadata()?;
    Ok((metadata.dev(), metadata.ino()))
}

fn save_progress(host: &Path, root: &Path, binding: &Binding, known: &HistoryCheckpoint) -> Demo {
    let mut file = File::create_new(host.join("progress.json"))?;
    serde_json::to_writer(&mut file, &(source(root)?, SHIFT, binding, OP, known))?;
    file.sync_all()?;
    File::open(host)?.sync_all()?;
    Ok(())
}

fn load_progress(host: &Path, root: &Path, binding: &Binding) -> Demo<HistoryCheckpoint> {
    let file = File::open(host.join("progress.json"))?;
    let mut bytes = Vec::new();
    file.take(4097).read_to_end(&mut bytes)?;
    if bytes.len() > 4096 {
        return Err(Error::Corrupt.into());
    }
    let (origin, shift, stored, operation, checkpoint): (
        (u64, u64),
        (&str, u64),
        Binding,
        &str,
        HistoryCheckpoint,
    ) = serde_json::from_slice(&bytes)?;
    if (origin, shift, &stored, operation) != (source(root)?, SHIFT, binding, OP) {
        return Err(Error::Stale.into());
    }
    Ok(checkpoint)
}
