//! 临时目录模拟单一来源。真实宿主须在每次访问前核实来源、账号、工作区和当前权限，
//! 在独立可信位置按会话与控制代次保存两份进度及未决请求。这里仅在内存中交接。
use loushang::harness::{
    Action, Binding, Entry, HistoryCheckpoint, ResumeSelection, Session, SessionDirectory,
    inputs::{Change, Checkpoint, Lane, Receipt, Request, Status, View},
};
use std::{error::Error, io::Write, os::unix::fs::PermissionsExt, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Desk {
    root: tempfile::TempDir,
    binding: Binding,
    saved: Vec<u8>,
    queue: Checkpoint,
    confirmed: Entry,
}

struct Review {
    previous: u64,
    candidate: HistoryCheckpoint,
    pending: u64,
}

fn main() -> Result<()> {
    let desk = prepare()?;
    let progress = review(
        desk.root.path(),
        &desk.binding,
        Some(&desk.saved),
        &desk.queue,
        &desk.confirmed,
    )?;
    writeln!(
        std::io::stdout().lock(),
        "队列进度未变。主历史可从第 {} 条确认至第 {} 条。第 {} 条待核实，暂停接管。",
        progress.previous,
        progress.candidate.revision(),
        progress.pending
    )?;
    desk.root.close()?;
    Ok(())
}

fn prepare() -> Result<Desk> {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "weekly".into(),
        product: "reports".into(),
        workspace: "library".into(),
        model: "offline".into(),
    };
    let mut writer = SessionDirectory::scan(root.path())?.create(binding.clone())?;
    let empty = writer.create_inputs()?.checkpoint();
    let begin = Action::Begin {
        prompt: "统计本周借阅量".into(),
    };
    let first = append(&mut writer, "weekly-count", begin)?;
    let queue = queue_follow_up(&mut writer, empty, first.sequence)?;
    let saved = initial_progress(root.path(), &binding, first)?;
    let confirmed = add_replies(&mut writer)?;
    drop(writer);
    Ok(Desk {
        root,
        binding,
        saved,
        queue,
        confirmed,
    })
}

fn initial_progress(path: &Path, binding: &Binding, first: Entry) -> Result<Vec<u8>> {
    let snapshot = Session::inspect(path, binding)?.ok_or("未找到新建会话")?;
    let through = first.sequence;
    if snapshot.binding() != binding
        || !snapshot.ancestry().is_empty()
        || snapshot.since(0)? != [first]
    {
        return Err("主历史与原请求和回执不符".into());
    }
    Ok(serde_json::to_vec(&snapshot.history_checkpoint(through)?)?)
}

fn add_replies(writer: &mut Session) -> Result<Entry> {
    // 模拟两次追加。交接时只带上第一项的完整原操作和成功写入的序号。
    let reply = Action::Assistant {
        text: "本周共借出 32 册。".into(),
        calls: vec![],
    };
    let confirmed = append(writer, "weekly-answer", reply)?;
    writer.apply(
        "weekly-question",
        Action::Assistant {
            text: "需要按分类汇总吗？".into(),
            calls: vec![],
        },
    )?;
    Ok(confirmed)
}

fn review(
    path: &Path,
    binding: &Binding,
    saved: Option<&[u8]>,
    queue: &Checkpoint,
    confirmed: &Entry,
) -> Result<Review> {
    let known = load_progress(saved)?;
    let directory = SessionDirectory::scan(path)?;
    let selected = directory.prepare_resume(&directory.summary(&binding.session)?)?;
    let additions = unverified_suffix(&selected, &known, queue)?;
    let pending = check_reply(additions, confirmed)?;
    // 只生成候选。可见性不能证明写入已持久化，也不授予接管或重发权限。
    Ok(Review {
        previous: known.revision(),
        candidate: selected.snapshot().history_checkpoint(confirmed.sequence)?,
        pending,
    })
}

fn unverified_suffix<'a>(
    selected: &'a ResumeSelection<'_>,
    known: &HistoryCheckpoint,
    queue: &Checkpoint,
) -> Result<&'a [Entry]> {
    let additions = selected.snapshot().since_checkpoint(known)?;
    if selected.preview_inputs(queue)?.checkpoint() != *queue {
        return Err("队列有新增，先核对排队请求".into());
    }
    Ok(additions)
}

fn check_reply(additions: &[Entry], confirmed: &Entry) -> Result<u64> {
    let [answer, pending] = additions else {
        return Err("新增记录数量不符，保留原进度".into());
    };
    if answer != confirmed {
        return Err("新增历史与交接材料不符，保留原进度".into());
    }
    Ok(pending.sequence)
}

fn load_progress(saved: Option<&[u8]>) -> Result<HistoryCheckpoint> {
    let saved = saved.ok_or("缺少原进度，暂停核对")?;
    if saved.len() > 1024 {
        return Err("进度记录超限，暂停核对".into());
    }
    serde_json::from_slice(saved).map_err(|_| "进度记录无效，暂停核对".into())
}

fn append(writer: &mut Session, op: &str, action: Action) -> Result<Entry> {
    let receipt = writer.apply(op, action.clone())?;
    if !receipt.fresh {
        return Err("操作已存在，暂停并核对原记录".into());
    }
    Ok(Entry {
        sequence: receipt.sequence,
        op: op.into(),
        action,
    })
}

fn queue_follow_up(writer: &mut Session, empty: Checkpoint, turn: u64) -> Result<Checkpoint> {
    let request = Request {
        id: "month".into(),
        operator: "librarian".into(),
        change: Change::Submit {
            lane: Lane::FollowUp,
            text: "下一个任务统计本月借阅量".into(),
            configuration: "reports-v1".into(),
        },
    };
    let current = writer.inputs()?;
    if current.checkpoint() != empty {
        return Err("队列已变，暂停排队".into());
    }
    let receipt = writer.change_inputs(&current, request.clone())?;
    let queued = writer.inputs()?;
    queued.verify_prefix(&empty)?;
    verify_admission(&queued, &request, receipt, turn)?;
    Ok(queued.checkpoint())
}

fn verify_admission(queued: &View, request: &Request, receipt: Receipt, turn: u64) -> Result<()> {
    let record = queued.find(&request.id).ok_or("未找到排队记录")?;
    let first = Receipt {
        position: 1,
        fresh: true,
    };
    if receipt != first
        || record.position != receipt.position
        || queued.checkpoint().position != record.position
        || &record.request != request
        || record.leaf != turn
        || record.turn != Some(turn)
        || queued.status(&request.id) != Some(Status::Queued)
    {
        return Err("受理证据不符，保留原请求".into());
    }
    Ok(())
}

#[test]
fn lost_evidence_stops_before_accepting_any_progress() -> Result<()> {
    let desk = prepare()?;
    let review_saved = |saved: Option<&[u8]>| {
        review(
            desk.root.path(),
            &desk.binding,
            saved,
            &desk.queue,
            &desk.confirmed,
        )
    };
    let inspect = || Session::inspect(desk.root.path(), &desk.binding);
    let before = inspect()?.expect("fixture exists before review");
    assert_eq!(before.state(), &loushang::harness::State::Running);
    // The original history is present and can be read, but it cannot replace lost evidence.
    for (saved, reason) in [
        (None, "缺少原进度，暂停核对"),
        (Some(&[0_u8; 1025][..]), "进度记录超限，暂停核对"),
    ] {
        let error = review_saved(saved).err().ok_or("未保留原进度却继续核对")?;
        assert_eq!(error.to_string(), reason);
    }
    assert!(review_saved(Some(b"{}")).is_err());
    let progress = review_saved(Some(&desk.saved))?;
    assert_eq!(progress.previous, 1);
    assert_eq!(progress.candidate.revision(), 2);
    assert_eq!(progress.pending, 3);
    let after = inspect()?.expect("review must preserve the original session");
    assert_eq!(before.since(0)?, after.since(0)?);
    assert_eq!(before.state(), after.state());
    desk.root.close()?;
    Ok(())
}

#[test]
fn byte_budget_applies_before_decoding() -> Result<()> {
    let mut bytes = prepare()?.saved;
    assert!(bytes.len() < 1024);
    bytes.resize(1024, b' ');
    assert_eq!(load_progress(Some(&bytes))?.revision(), 1);
    bytes.push(b' ');
    assert!(load_progress(Some(&bytes)).is_err());
    Ok(())
}
