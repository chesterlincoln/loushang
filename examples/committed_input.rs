//! Trusted, single-owner controller. The example keeps its evidence in memory.
//! A real host must retain it independently, recheck control before every
//! operation and investigate uncertain outcomes before attempting further work.
use loushang::harness::{
    Action, Binding, SessionDirectory,
    inputs::{Change, Lane, Request, Status},
};
use std::{fs, io::Write, os::unix::fs::PermissionsExt};

fn submit(id: &str, lane: Lane, text: &str) -> Request {
    Request {
        id: id.into(),
        operator: "owner".into(),
        change: Change::Submit {
            lane,
            text: text.into(),
            configuration: "local".into(),
        },
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let origin = Binding {
        session: "inventory".into(),
        workspace: "local".into(),
        model: "offline".into(),
        product: "plan".into(),
    };
    let directory = SessionDirectory::scan(home.path())?;
    let mut writer = directory.create(origin.clone())?;
    let mut expected = writer.create_inputs()?.checkpoint();
    writer.apply(
        "start",
        Action::Begin {
            prompt: "起草迁移清单".into(),
        },
    )?;
    let later = submit("report", Lane::FollowUp, "校对变更说明");
    let correction = submit("scope", Lane::Steering, "仅统计未迁移项");
    for request in [&later, &correction] {
        let view = writer.inputs()?;
        if view.checkpoint() != expected {
            return Err("队列有变化，暂停受理".into());
        }
        let receipt = writer.change_inputs(&view, request.clone())?;
        let after = writer.inputs()?;
        after.verify_prefix(&expected)?;
        let item = after.find(&request.id).ok_or("未找到受理记录")?;
        if !receipt.fresh
            || receipt.position != expected.position + 1
            || item.position != receipt.position
            || after.checkpoint().position != receipt.position
            || item.request != *request
            || item.leaf != view.leaf()
            || item.turn != view.turn()
            || after.status(&request.id) != Some(Status::Queued)
        {
            return Err("受理状态未知，请核对原始请求".into());
        }
        expected = after.checkpoint();
    }
    // Simulate the Agent confirming an eligible boundary and continuation
    // budget. No live sampling, model delivery or tool execution takes place.
    writer.apply(
        "answer",
        Action::Assistant {
            text: "已有初稿".into(),
            calls: vec![],
        },
    )?;
    let ready = writer.inputs()?;
    if ready.checkpoint() != expected
        || !ready
            .next(Lane::Steering)
            .is_some_and(|r| r.request == correction)
        || !ready
            .next(Lane::FollowUp)
            .is_some_and(|r| r.request == later)
    {
        return Err("预期输入有变化，请重新核实".into());
    }
    let n = writer.commit_input(&ready, &correction)?;
    let history = writer.since(0)?.to_vec();
    drop(writer);

    let directory = SessionDirectory::scan(home.path())?;
    let item = directory.summary(&origin.session)?;
    let selected = directory.prepare_resume(&item)?;
    if selected.snapshot().binding() != &origin
        || selected.snapshot().since(0)? != history
        || !matches!(history.last(), Some(entry) if entry.sequence==n && matches!(&entry.action, Action::Input(c) if c.lane()==Lane::Steering))
    {
        return Err("会话已变化，暂停接管".into());
    }
    let mut resumed = selected.resume_at_inputs(&expected)?;
    let view = resumed.inputs()?;
    if view.checkpoint() != expected
        || view.status("scope") != Some(Status::Committed(n))
        || view.status("report") != Some(Status::Held)
        || !view.find("report").is_some_and(|r| r.request == later)
    {
        return Err("请核对原任务和队列进度".into());
    }
    let mut accepted = view.committed();
    let (at, original) = accepted.next().ok_or("缺少本地收录记录")?;
    if accepted.next().is_some() || at != n || original.request != correction {
        return Err("收录记录与原请求不一致".into());
    }
    writeln!(
        std::io::stdout().lock(),
        "本地会话第 {at} 条已收录范围补充，模型接收情况未知。原任务已中断，校对请求留待确认。"
    )?;
    Ok(())
}
