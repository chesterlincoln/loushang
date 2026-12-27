//! 本例只演示同机受信控制切换，目录仅供此次运行使用。
use custody::{
    Actor::{Deputy, Editor},
    Control, Executor, Point,
    Scope::Execute as Archive,
};
use loushang::{
    agent::Failure,
    ai::Cancellation,
    harness::Disposition,
    harness::governance::approval::{Answer, Review},
    hosting::WorkspaceRoots,
};
use std::{
    fs::DirBuilder,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
};

type Demo<T> = Result<T, Box<dyn std::error::Error>>;
fn register(dir: &tempfile::TempDir) -> Demo<(Control, Executor)> {
    let project = dir.path().join("project");
    let state = dir.path().join("state");
    for path in [&project, &state] {
        DirBuilder::new().mode(0o700).create(path)?;
    }
    let roots = WorkspaceRoots::open(&project, &state, &[])?;
    let stamp = roots.registration_stamp()?;
    roots.try_release().map_err(|(err, _)| err)?;
    Control::open(&project, &state, &stamp)
}
// 只为固定本机任务模拟本次受信决定。每次必须先展开，再按同一份详情核对。
fn answer(item: Review<'_>) -> Option<Answer> {
    let Some(details) = item.details() else {
        return Some(item.open());
    };
    let impact = &details.impact;
    if details.tool == "archive"
        && *details.arguments == serde_json::json!({})
        && impact.action == "归档一份"
        && impact.target == "收件箱/42"
        && impact.parameters == "保留原件"
        && impact.permissions == "读条目、写入内存归档箱"
        && impact.consequences == "增加一份副本，不外发"
    {
        Some(details.approve())
    } else {
        Some(item.refuse())
    }
}

async fn transfer(office: &mut Control, runner: &mut Executor) -> Demo<()> {
    let old = office.grant(Editor, Archive).map_err(|_| "未授权")?;
    let mut replacement = None;
    let result = runner
        .archive(1, Editor, &old, &Cancellation::new(), answer, |p| {
            if p == Point::Started {
                replacement = office.takeover(&old, Deputy, Archive).ok();
            }
        })
        .await;
    let next = replacement.ok_or("控制权未转移")?;
    if result != Err(Failure::Unresolved) || !runner.needs_cleanup() {
        return Err("未确认清理责任".into());
    }
    office.revoke(&next).map_err(|_| "撤销失败")?;
    Ok(())
}

fn settle(mut runner: Executor) -> Demo<()> {
    if runner.maintain() != Ok(Some(Disposition::Succeeded)) || runner.archived() != 1 {
        return Err("未能核对归档结果".into());
    }
    Ok(())
}
fn report(text: &str) -> io::Result<()> {
    let mut output = io::stdout().lock();
    writeln!(output, "{text}")?;
    output.flush()
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Demo<()> {
    let dir = tempfile::tempdir()?;
    let (mut office, mut runner) = register(&dir)?;
    transfer(&mut office, &mut runner).await?;
    let progress = report("已接管，原执行者仍在核实。");
    settle(runner)?;
    office.release().map_err(|(err, _)| err)?;
    dir.close()?;
    progress?;
    report("归档启动后接管，原执行者核实 1 份并完成清理。")?;
    Ok(())
}
