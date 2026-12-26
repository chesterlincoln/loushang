//! The private host owns the account, session and queue. Recheck real control
//! before every read or change. An admission receipt never starts work.
use loushang::harness::{
    Action, Binding, Error, Session, SessionDirectory,
    inputs::{Change, Checkpoint, Lane, Request, Status, View},
};
use std::os::unix::fs::PermissionsExt;

fn verify_handoff(
    view: &View,
    saved: Option<&Checkpoint>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mark = saved.ok_or("缺少可信校验点，结果未知，请保留草稿")?;
    view.verify_prefix(mark)?;
    Ok(())
}

fn reopen(
    root: &std::path::Path,
    expected: &Binding,
) -> Result<Session, Box<dyn std::error::Error>> {
    let dir = SessionDirectory::scan(root)?;
    let selection = dir.prepare_resume(&dir.summary(&expected.session)?)?;
    if selection.snapshot().binding() != expected {
        return Err("会话发生变化".into());
    }
    Ok(selection.resume()?)
}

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
        current.verify_prefix(&expected)?;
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
            || proof.position != receipt.position
            || confirmed.status(id) != Some(Status::Queued)
        {
            return Err("受理证据不符，保留草稿".into());
        }
        expected = confirmed.checkpoint();
        println!("第 {} 项已排队，尚未交付", receipt.position);
    }
    drop(writer);

    let mut resumed = reopen(root.path(), &binding)?;
    let recovered = resumed.inputs()?;
    // An empty external store leaves continuity unknown. Do not resubmit.
    assert!(verify_handoff(&recovered, None).is_err());
    verify_handoff(&recovered, Some(&expected))?;
    if recovered.status("next") != Some(Status::Held) {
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
    match resumed.change_inputs(&recovered, cancellation.clone()) {
        Ok(_) => (), // Simulate a missed receipt even on success.
        Err(Error::Io) => eprintln!("撤回结果未知，按原标识复核，不重发"),
        Err(e) => return Err(e.into()),
    }
    drop(resumed);
    let mut checked_writer = reopen(root.path(), &binding)?;
    let checked = checked_writer.inputs()?;
    checked.verify_prefix(&expected)?;
    let proof = checked.find("cancel-month").ok_or("撤回结果未知")?;
    if proof.request != cancellation
        || proof.leaf != recovered.leaf()
        || proof.turn != recovered.turn()
        || checked.status("next") != Some(Status::Withdrawn(proof.position))
    {
        return Err("撤回内容不符，请核实原记录".into());
    }
    expected = checked.checkpoint();
    if checked.status("fix") != Some(Status::Held) {
        return Err("请复核补充内容".into());
    }
    println!(
        "已核实月报撤回，分馆补充须重新决定，未启动新任务。已核到第 {} 项",
        expected.position
    );
    Ok(())
}
