//! 本机私有合成目录，命令 save 后再用 read 查看。示例仅信任自己写入的原件。
use loushang::harness::{
    Action, Binding, Error, SessionDirectory,
    context::{
        Item,
        compaction::{Cause, Job, prepare, reopen},
        reduction::{Batch, Cancellation, Coordinator, Failure, Reducer},
    },
};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};
type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;
const TASK: &str = "day-1";
const SCOPE: &str = "ledger-local-v1";

struct Totals;
impl Reducer<String> for Totals {
    async fn reduce(&self, batch: Batch<'_, String>) -> std::result::Result<Item<String>, Failure> {
        let [source] = batch.items else {
            return Err(Failure::Rejected);
        };
        if batch.cancel.is_cancelled() || !source.content.contains("全部到货") {
            return Err(Failure::Rejected);
        }
        let note = "已核到货";
        Ok(Item::new("receipt", note.len() as u64, note.to_owned()))
    }
}

fn create_source(root: &Path) -> Result<SessionDirectory> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(root)?;
    fs::DirBuilder::new()
        .mode(0o700)
        .create(root.join("sessions"))?;
    let dir = SessionDirectory::scan(&root.join("sessions"))?;
    let mut log = dir.create(Binding {
        session: "boxes".into(),
        product: "supply".into(),
        workspace: "store".into(),
        model: "local".into(),
    })?;
    log.apply(
        "start",
        Action::Begin {
            prompt: "核对昨天送达的每箱原料，确认是否还有缺件。".into(),
        },
    )?;
    log.apply(
        "answer",
        Action::Assistant {
            text: "全部到货".into(),
            calls: vec![],
        },
    )?;
    log.apply(
        "end",
        Action::Finish {
            success: true,
            reason: "done".into(),
        },
    )?;
    Ok(SessionDirectory::scan(&root.join("sessions"))?)
}

async fn save(root: &Path) -> Result {
    let dir = create_source(root)?;
    let history = dir.preview(&dir.summary("boxes")?)?.history_checkpoint(3)?;
    let job = Job {
        id: TASK.into(),
        scope: SCOPE.into(),
        session: "boxes".into(),
        cause: Cause::Manual,
        through: 3,
        bytes: 32,
        queue: None,
        history,
    };
    let draft = prepare(
        &Coordinator::default(),
        job,
        &dir,
        |j| j.scope == SCOPE,
        &Totals,
        &Cancellation::new(),
    )
    .await?;
    draft.confirm(
        &dir,
        SCOPE,
        |_, note| note == "已核到货",
        |bytes| commit(root, bytes).map_err(|_| Error::Io),
    )?;
    writeln!(
        io::stdout().lock(),
        "已确认本地摘要。原会话仍保留三条记录。"
    )?;
    Ok(())
}

fn commit(root: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(root.join("confirmed"))?;
    File::open(root)?.sync_all()
}

fn confirmed(root: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(root.join("confirmed"))?
        .take(262145)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read(root: &Path) -> Result {
    let bytes = confirmed(root)?;
    let dir = SessionDirectory::scan(&root.join("sessions"))?;
    let note = reopen(&dir, TASK, SCOPE, &bytes)?;
    if note.text() != "已核到货" || note.job().through != 3 || dir.summary("boxes")?.revision() != 3
    {
        return Err("无法核实原记录".into());
    }
    writeln!(
        io::stdout().lock(),
        "已从第 1 至 3 条原文恢复摘要“已核到货”。"
    )?;
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result {
    let args = std::env::args_os().collect::<Vec<_>>();
    let [_, command, dir] = &args[..] else {
        return Err("使用 save 或 read 和授权私有目录的绝对路径".into());
    };
    let root = Path::new(dir);
    if !root.is_absolute() {
        return Err("需要绝对路径".into());
    }
    if command == "save" {
        save(root).await
    } else if command == "read" {
        read(root)
    } else {
        Err("未知操作".into())
    }
}
