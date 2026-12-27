//! Standalone checks against a temporary synthetic project on a qualified Linux host.
use loushang::hosting::*;
use std::{fs, time::Duration};

fn open(path: &str, root: &std::path::Path) -> Result<Workspace, Error> {
    Workspace::open(
        root,
        vec![Grant {
            path: "task".into(),
            writable: false,
        }],
        Command {
            argv: vec![path.into()],
            timeout: Duration::from_secs(3),
        },
    )
}

// Keep the workspace with the caller, including when the owner cannot be reached.
async fn inspect(
    workspace: &mut Workspace,
    path: &str,
    may_stop: bool,
) -> Result<CheckReceipt, Error> {
    let plan = workspace.plan(Operation::Check)?;
    let version = plan.version().to_owned();
    // The host approves this exact disposable fixture and records its intent before handoff.
    let check = workspace.start_check(plan, &Cancellation::new())?;
    let receipt = match workspace.finish_check_receipt(&check).await {
        Ok(r) => r,
        Err(Error::Unknown) => {
            println!("暂时无法确认收尾。保留原意图，核实后再决定，勿自动重发。");
            let pending = workspace.pending_check().ok_or(Error::Unknown)?;
            // Recheck permission for this exact attempt separately from the wait.
            if may_stop {
                pending.cancel();
            }
            let mut delay = Duration::from_millis(10);
            tokio::time::timeout(Duration::from_secs(2), async {
                loop {
                    tokio::time::sleep(delay).await;
                    match workspace.finish_check_receipt(&pending).await {
                        Err(Error::Unknown) if workspace.pending_check().is_some() => {
                            delay = (delay * 2).min(Duration::from_millis(250))
                        }
                        result => return result,
                    }
                }
            })
            .await
            .map_err(|_| Error::Unknown)??
        }
        Err(e) => return Err(e),
    };
    assert_eq!(receipt.plan().version(), version);
    assert_eq!(receipt.command().argv, [path]);
    Ok(receipt)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    fs::write(root.path().join("task"), "A")?;
    for path in [
        "/usr/bin/ls-review-absent-command",
        "/usr/bin/false",
        "/usr/bin/true",
    ] {
        let mut workspace = open(path, root.path())?;
        // This demonstration has no additional permission for a directed stop.
        let receipt = inspect(&mut workspace, path, false).await?;
        let result = receipt.outcome();
        let label = match result {
            CheckOutcome::Exited(0) => "命令正常退出，退出码 0。仍须核对任务结果。",
            CheckOutcome::Exited(_) => "命令正常退出，退出码非零。请核实测试是否实际执行。",
            CheckOutcome::LaunchFailed(_) => "程序未启动。请检查程序和解释器，不能作为失败基线。",
            CheckOutcome::Unavailable(_) => "隔离或快照准备失败，请核查宿主运行条件。",
            CheckOutcome::Cancelled => "已取消。请确认是否需要重新申请检查。",
            CheckOutcome::Unknown if receipt.cleanup() == Cleanup::Late => {
                "已迟到核实资源释放。仍须核实原操作，勿自动重发。"
            }
            CheckOutcome::Timeout => "检查超时。请核实原操作，不得自动重试。",
            CheckOutcome::Signalled(_) => "程序被信号终止，不能作为失败基线。",
            _ => "执行证据不完整。请核实原操作，勿自动重发。",
        };
        println!("{result:?}  {label}");
        if matches!(result, CheckOutcome::Unknown | CheckOutcome::Unavailable(_)) {
            return Err(Error::Unknown.into());
        }
    }
    Ok(())
}
