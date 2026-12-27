//! 一次离线交权。合成宿主独占私有目录，原任务从未启动，未启用队列。
use loushang::harness::continuation::{
    Access, Admission, Head, Intent, Proof, commit, lookup, preview,
};
use loushang::harness::{
    Action, Binding, Error, HistoryCheckpoint, Session, SessionDirectory, State,
};
use std::{
    fs::{self, File},
    io::{self, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// 固定一个本地读者。生产环境由登记租约、准入和持久受理记录提供。
struct Host {
    root: File,
    original: Binding,
    approved: Option<Intent>,
    confirmed: Option<Proof>,
}
impl Access for Host {
    fn readable(&self) -> bool {
        true
    }
    fn confirm(&self, head: &Head, file: &File) -> bool {
        let identity = |f: &File| f.metadata().map(|m| (m.dev(), m.ino()));
        matches!((identity(&self.root),identity(file)),(Ok(a),Ok(b)) if a==b)
            && head.source == "west-1"
            && head.binding == self.original
    }
    fn authorized(&self, request: &Intent) -> bool {
        request.base.writer == 5 && self.approved.as_ref() == Some(request)
    }
    fn receipt(&self, op: &str) -> Option<&Proof> {
        self.confirmed
            .as_ref()
            .filter(|saved| saved.intent.id == op)
    }
}

fn checkpoint(path: &Path, writer: &Session) -> Result<HistoryCheckpoint> {
    let view = Session::inspect(path, writer.binding())?.ok_or(Error::Stale)?;
    if view.since(0)? != writer.since(0)? {
        return Err(Error::Stale.into());
    }
    Ok(view.history_checkpoint(view.revision())?)
}

fn original(path: &Path, binding: &Binding) -> Result<Head> {
    let live = SessionDirectory::scan(path)?.create_first(binding, "start", "核对原稿")?;
    let history = checkpoint(path, live.session())?;
    Ok(Head {
        source: "west-1".into(),
        binding: binding.clone(),
        writer: 5,
        history,
        inputs: None,
    })
}

// 演示原写者已退出，已独立授权显式中断，且能确认没有在途效果。
fn close_old(path: &Path, host: &Host, head: &mut Head) -> Result<()> {
    let dir = SessionDirectory::scan_checked(path, |file| host.confirm(head, file))?;
    let old = dir.prepare_resume(&dir.summary(&head.binding.session)?)?;
    if !old.snapshot().since_checkpoint(&head.history)?.is_empty() {
        return Err(Error::Stale.into());
    }
    let writer = old.resume()?;
    assert_eq!(writer.since(1)?[0].action, Action::Interrupt);
    head.history = checkpoint(path, &writer)?;
    Ok(())
}

fn run(path: &Path, host: &mut Host, choice: &str) -> Result<u64> {
    let mut base = original(path, &host.original)?;
    assert_eq!(preview(path, host, &base)?, State::Running);
    close_old(path, host, &mut base)?;
    let request = Intent {
        base,
        id: "again-7".into(),
        next: 8,
        choice: choice.into(),
        text: "按核对结果继续".into(),
    };
    assert_eq!(commit(path, host, &request).err(), Some(Error::Denied));
    // 模拟用户另行确认完整目标和本次输入。两个编号分别指向不可变的合成配置。
    host.approved = Some(request.clone());
    let Admission::New(live) = commit(path, host, &request)? else {
        return Err(Error::Conflict.into());
    };
    host.confirmed = Some(live.proof().clone());
    host.approved = None;
    drop(live); // 未向客户端交付成功回执。保留独立确认，释放原写者。
    lookup(path, host, "again-7").map_err(Into::into)
}

fn exercise(choice: &str) -> Result<u64> {
    let root = tempfile::tempdir()?;
    let path = root.path();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    let mut host = Host {
        root: File::open(path)?,
        original: Binding {
            session: "draft".into(),
            workspace: "west".into(),
            product: "desk".into(),
            model: "old".into(),
        },
        approved: None,
        confirmed: None,
    };
    run(path, &mut host, choice)
}

fn main() -> Result<()> {
    let mut out = io::stdout().lock();
    for choice in ["Gold-v1", "Blue-v2"] {
        let position = exercise(choice)?;
        writeln!(out, "{choice} · 已重新授权，旧许可未沿用")?;
        writeln!(out, "again-7 已受理，第 {position} 条")?;
        writeln!(out, "未调用模型，请勿重发。")?;
    }
    out.flush()?;
    Ok(())
}
