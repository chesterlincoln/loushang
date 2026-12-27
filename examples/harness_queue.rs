//! The private host owns the account, session and queue. Recheck real control
//! before every read or change. An admission receipt never starts work.
use loushang::harness::{
    Action, Binding, Error, SessionDirectory,
    inputs::{Change, Lane, Request, Status},
};
use std::{io::Write, os::unix::fs::PermissionsExt};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The demo removes this directory on exit. Real hosts must retain the
    // session, trusted checkpoints and draft revisions beyond the client.
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "audit".into(),
        workspace: "bookshop".into(),
        model: "offline".into(),
        product: "notes".into(),
    };
    let mut writer = SessionDirectory::scan(root.path())?.create(binding.clone())?;
    // In production the trusted host must save every confirmed checkpoint
    // outside this queue. This example keeps it in memory during handoff.
    let mut expected = match writer.create_inputs() {
        Ok(view) => view.checkpoint(),
        // Only for this known fresh, vacant name. Capacity on an existing
        // file can also mean the data exceeds the supported size.
        Err(Error::Capacity | Error::Busy) => {
            return Err(
                "会话已创建，队列尚未启用。保留草稿和会话，核实来源容量与竞争后再决定".into(),
            );
        }
        Err(e) => return Err(e.into()),
    };
    writer.apply(
        "report",
        Action::Begin {
            prompt: "汇总本周借阅".into(),
        },
    )?;
    for (id, lane, text) in [
        ("next", Lane::FollowUp, "再做一份月报"),
        ("fix", Lane::Steering, "按分馆统计"),
    ] {
        let current = writer.inputs()?;
        if current.checkpoint() != expected {
            return Err("队列进度已变化，暂停受理并核对原记录".into());
        }
        let request = Request {
            id: id.into(),
            operator: "librarian".into(),
            change: Change::Submit {
                lane,
                text: text.into(),
                configuration: "catalog-v1".into(),
            },
        };
        let receipt = writer.change_inputs(&current, request.clone())?;
        let confirmed = writer.inputs()?;
        confirmed.verify_prefix(&expected)?;
        let proof = confirmed.find(id).ok_or("受理结果未知，保留草稿")?;
        if proof.request != request
            || proof.leaf != current.leaf()
            || proof.turn != current.turn()
            || !receipt.fresh
            || proof.position != expected.position + 1
            || proof.position != confirmed.checkpoint().position
            || proof.position != receipt.position
            || confirmed.status(id) != Some(Status::Queued)
        {
            return Err("受理证据不符，保留草稿".into());
        }
        expected = confirmed.checkpoint();
        writeln!(
            std::io::stdout().lock(),
            "第 {} 项已排队，尚未交付",
            receipt.position
        )?;
    }
    // Keep the trusted history selection as well as the confirmed queue head.
    let dir = SessionDirectory::scan(root.path())?;
    let running = dir.summary(&binding.session)?;
    drop(writer);
    let selected = dir.prepare_resume(&running)?;
    if selected.snapshot().binding() != &binding {
        return Err("会话发生变化".into());
    }
    let mut resumed = selected.resume_at_inputs(&expected)?;
    let recovered = resumed.inputs()?;
    if recovered.checkpoint() != expected
        || recovered.status("next") != Some(Status::Held)
        || recovered.status("fix") != Some(Status::Held)
    {
        return Err("请复核原任务".into());
    }
    // Withdraw the old follow-up. Simulate losing its acknowledgement.
    let cancellation = Request {
        id: "cancel-month".into(),
        operator: "librarian".into(),
        change: Change::Withdraw {
            target: "next".into(),
        },
    };
    let idle = dir.summary(&binding.session)?;
    match resumed.change_inputs(&recovered, cancellation.clone()) {
        Ok(_) => (), // Simulate a missed receipt even on success.
        Err(Error::Io) => writeln!(
            std::io::stderr().lock(),
            "撤回结果未知，按原标识复核，不重发"
        )?,
        Err(e) => return Err(e.into()),
    }
    drop(resumed);
    // Review the only unacknowledged request before any recovery write.
    let selected = dir.prepare_resume(&idle)?;
    if selected.snapshot().binding() != &binding
        || selected.snapshot().revision() != recovered.leaf()
    {
        return Err("会话已变化，暂停核对".into());
    }
    let checked = selected.preview_inputs(&expected)?;
    let proof = checked.find("cancel-month").ok_or("撤回结果未知")?;
    if proof.position != expected.position + 1
        || proof.position != checked.checkpoint().position
        || proof.request != cancellation
        || proof.leaf != recovered.leaf()
        || proof.turn != recovered.turn()
        || checked.status("next") != Some(Status::Withdrawn(proof.position))
    {
        return Err("撤回内容不符，请核实原记录".into());
    }
    expected = checked.checkpoint();
    let mut writer = selected.resume_at_inputs(&expected)?;
    let final_view = writer.inputs()?;
    if final_view.checkpoint() != expected
        || final_view.status("next") != Some(Status::Withdrawn(expected.position))
        || final_view.status("fix") != Some(Status::Held)
    {
        return Err("请复核补充内容".into());
    }
    writeln!(
        std::io::stdout().lock(),
        "已核实月报撤回，分馆补充须重新决定，未启动新任务。已核到第 {} 项",
        expected.position
    )?;
    Ok(())
}
