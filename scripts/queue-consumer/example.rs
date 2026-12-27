//! 合成的受信单写者。实际应用需在独立存储保存意图、授权代次和两项进度。
use loushang::{
    agent::Exit,
    ai::Cancellation,
    harness::inputs::{Change, Lane, Request, Status},
};
use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
};
use tool_consumer::Desk;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let mut enrolled = None;
    let mut desk = Desk::start(home.path(), "west", |mark| {
        enrolled = Some(mark.clone());
        Ok(())
    })?;
    if enrolled.as_ref() != Some(desk.checkpoint()) {
        return Err("启用状态待核实".into());
    }
    for (id, change) in [
        (
            "9",
            Change::Submit {
                lane: Lane::FollowUp,
                text: "标题".into(),
                configuration: "west".into(),
            },
        ),
        (
            "8",
            Change::Submit {
                lane: Lane::Steering,
                text: "按件".into(),
                configuration: "west".into(),
            },
        ),
        ("7", Change::Withdraw { target: "9".into() }),
    ] {
        desk.change(Request {
            id: id.into(),
            operator: "editor".into(),
            change,
        })?;
    }
    let expected = desk.checkpoint().clone();
    let latest = Arc::new(Mutex::new(1_u64));
    let saved = latest.clone();
    desk.save_progress(move |entry| {
        let mut n = saved.lock().map_err(|_| loushang::harness::Error::Io)?;
        if *n + 1 != entry.sequence {
            return Err(loushang::harness::Error::Stale);
        }
        *n = entry.sequence;
        Ok(())
    });
    let (report, view) = desk
        .drive(3, Cancellation::new(), |_| {})
        .await
        .map_err(|_| "执行结果待核实，请勿重发")?;
    if *latest.lock().map_err(|_| "进度待核实")? != view.leaf()
        || report.exit != Exit::Complete
        || report.turns != 2
        || view.checkpoint() != expected
        || view.status("8") != Some(Status::Committed(3))
        || view.status("9") != Some(Status::Withdrawn(3))
    {
        return Err("请核实原单及实际请求".into());
    }
    writeln!(
        std::io::stdout().lock(),
        "已收录“按件”并完成两轮离线问答。标题已撤回。"
    )?;
    Ok(())
}
