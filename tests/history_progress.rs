use loushang::harness::{
    Action, Binding, Error, HistoryCheckpoint, Session, SessionDirectory, SessionSnapshot,
    inputs::{Change, Checkpoint, Lane, Request, Status},
};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
use tempfile::TempDir;

type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn binding() -> Binding {
    Binding {
        session: "weekly".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "offline".into(),
    }
}

fn create(target: Binding) -> Result<(TempDir, Session)> {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let writer = SessionDirectory::scan(root.path())?.create(target)?;
    Ok((root, writer))
}

fn inspect(root: &TempDir, target: &Binding) -> Result<SessionSnapshot> {
    Session::inspect(root.path(), target)?.ok_or_else(|| "缺少已创建的会话".into())
}

fn save_confirmed_draft(root: &TempDir, mut writer: Session) -> Result<Vec<u8>> {
    let empty = inspect(root, &binding())?.history_checkpoint(0)?;
    assert_eq!(empty.revision(), 0);
    writer.rename("draft", 0, "初稿")?;
    drop(writer);
    let first = inspect(root, &binding())?;
    assert_eq!(first.since_checkpoint(&empty)?, first.since(0)?);
    Ok(serde_json::to_vec(&first.history_checkpoint(1)?)?)
}

fn resume_and_append_titles(root: &TempDir, saved: &[u8]) -> Result<HistoryCheckpoint> {
    let dir = SessionDirectory::scan(root.path())?;
    let selection = dir.prepare_resume(&dir.summary("weekly")?)?;
    let known: HistoryCheckpoint = serde_json::from_slice(saved)?;
    assert!(selection.snapshot().since_checkpoint(&known)?.is_empty());
    let mut writer = selection.resume()?;
    writer.rename("review", 1, "复核")?;
    writer.rename("final", 2, "定稿")?;
    Ok(known)
}

fn assert_partial_confirmation(current: &SessionSnapshot, known: HistoryCheckpoint) -> Result {
    let pending = current.since_checkpoint(&known)?;
    assert_eq!(pending.len(), 2);
    assert_eq!(pending[0].op, "review");
    assert_eq!(
        pending[0].action,
        Action::Rename {
            expected: 1,
            name: "复核".into()
        }
    );
    let partial = current.history_checkpoint(pending[0].sequence)?;
    assert_eq!(partial.revision(), 2);
    assert_eq!(current.since_checkpoint(&partial)?, &pending[1..]);
    assert_eq!(pending[1].op, "final");
    assert_eq!(known.revision(), 1);
    assert!(current.history_checkpoint(1)? == known);
    assert_eq!(current.since_checkpoint(&known)?, pending);
    Ok(())
}

#[test]
fn reopen_and_confirm_only_the_first_new_entry() -> Result {
    let (root, writer) = create(binding())?;
    let saved = save_confirmed_draft(&root, writer)?;
    let known = resume_and_append_titles(&root, &saved)?;
    let current = inspect(&root, &binding())?;
    assert_partial_confirmation(&current, known)?;
    for position in [4, u64::MAX] {
        assert!(matches!(
            current.history_checkpoint(position),
            Err(Error::Invalid)
        ));
    }
    Ok(())
}

#[test]
fn even_an_empty_prefix_requires_the_entire_binding() -> Result {
    let (root, _writer) = create(binding())?;
    let empty = inspect(&root, &binding())?.history_checkpoint(0)?;
    for other in [
        Binding {
            session: "other".into(),
            ..binding()
        },
        Binding {
            workspace: "other".into(),
            ..binding()
        },
        Binding {
            product: "other".into(),
            ..binding()
        },
        Binding {
            model: "other".into(),
            ..binding()
        },
    ] {
        let (dir, writer) = create(other)?;
        assert_eq!(
            inspect(&dir, writer.binding())?.since_checkpoint(&empty),
            Err(Error::Stale)
        );
    }
    Ok(())
}

fn titles(operations: &[(&str, &str)]) -> Result<SessionSnapshot> {
    let (dir, mut writer) = create(binding())?;
    for (index, (id, name)) in operations.iter().enumerate() {
        writer.rename(id, index as u64, name)?;
    }
    inspect(&dir, writer.binding())
}

#[test]
fn a_matching_last_entry_cannot_hide_an_earlier_change() -> Result {
    let draft = ("start", "初稿");
    let last = ("review", "复核");
    let known = titles(&[draft, last])?.history_checkpoint(2)?;
    assert!(titles(&[draft, last])?.since_checkpoint(&known)?.is_empty());
    for history in [
        titles(&[draft])?,
        titles(&[draft, ("review", "退回")])?,
        titles(&[("start", "草稿"), last])?,
        titles(&[("other", "初稿"), last])?,
        titles(&[("start", "草稿"), last, ("final", "定稿")])?,
    ] {
        assert_eq!(history.since_checkpoint(&known), Err(Error::Stale));
    }
    Ok(())
}

struct QueuedReport {
    root: TempDir,
    running: HistoryCheckpoint,
    empty_queue: Checkpoint,
    queued: Checkpoint,
    request: Request,
}

fn queue_monthly_report_during_weekly_report() -> Result<QueuedReport> {
    let (root, mut writer) = create(binding())?;
    let empty_queue = writer.create_inputs()?.checkpoint();
    writer.apply(
        "report",
        Action::Begin {
            prompt: "整理周报".into(),
        },
    )?;
    let running = inspect(&root, &binding())?.history_checkpoint(1)?;
    let view = writer.inputs()?;
    let request = Request {
        id: "next".into(),
        operator: "editor".into(),
        change: Change::Submit {
            lane: Lane::FollowUp,
            text: "整理月报".into(),
            configuration: "monthly".into(),
        },
    };
    writer.change_inputs(&view, request.clone())?;
    let queued = writer.inputs()?.checkpoint();
    assert!(queued != empty_queue);
    Ok(QueuedReport {
        root,
        running,
        empty_queue,
        queued,
        request,
    })
}

fn resume_with_verified_queue(report: &QueuedReport) -> Result<Session> {
    let dir = SessionDirectory::scan(report.root.path())?;
    let summary = dir.summary("weekly")?;
    let selected = dir.prepare_resume(&summary)?;
    assert!(
        selected
            .snapshot()
            .since_checkpoint(&report.running)?
            .is_empty()
    );
    assert!(matches!(
        selected.resume_at_inputs(&report.empty_queue),
        Err(Error::Stale)
    ));
    let retry = dir.prepare_resume(&summary)?;
    assert!(
        retry
            .snapshot()
            .since_checkpoint(&report.running)?
            .is_empty()
    );
    let preview = retry.preview_inputs(&report.queued)?;
    assert!(
        preview
            .find("next")
            .is_some_and(|entry| entry.request == report.request)
    );
    assert_eq!(preview.status("next"), Some(Status::Queued));
    Ok(retry.resume_at_inputs(&report.queued)?)
}

#[test]
fn queuing_and_recovery_advance_separate_checkpoints() -> Result {
    let report = queue_monthly_report_during_weekly_report()?;
    let mut resumed = resume_with_verified_queue(&report)?;
    let recovered = resumed.inputs()?;
    assert!(recovered.checkpoint() == report.queued);
    assert_eq!(recovered.status("next"), Some(Status::Held));
    let after = inspect(&report.root, &binding())?;
    let suffix = after.since_checkpoint(&report.running)?;
    assert_eq!(suffix.len(), 1);
    assert_eq!(suffix[0].action, Action::Interrupt);
    Ok(())
}
