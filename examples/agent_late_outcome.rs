//! 只读盘点。撤回后查看原任务的诊断，不向下一次盘点发送旧数据。
#![forbid(unsafe_code)]
#[path = "agent_late_outcome/host.rs"]
mod host;
use host::Desk;
use loushang::{agent::*, ai::Cancellation};
use std::process::ExitCode;

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let (mut desk, scanner) = Desk::open();
    let stop = Cancellation::new();
    let (r, ticket) = {
        let scan = run(&mut desk, Limits::default(), stop.clone());
        tokio::pin!(scan);
        let withdraw = async {
            let (token, ticket) = scanner.started.await.ok()?;
            stop.cancel();
            assert!(token.is_cancelled());
            scanner.write.send(Ok(())).ok()?;
            scanner.settling.await.ok()?;
            scanner.deadline.send(()).ok()?;
            Some(ticket)
        };
        // 启动前拒绝时直接取得报告。撤回完成后仍将同一驱动等到返回。
        tokio::select! {
            report = &mut scan => (report, None),
            ticket = withdraw => (scan.await, ticket),
        }
    };
    let Some(ticket) = ticket else {
        if r.exit == Exit::Failed(Failure::Policy) && desk.counts() == (0, 0, 0) {
            if desk.invalid_mode() {
                eprintln!("盘点未启动。请将 SCAN_MODE 设为 plain 或 stream 后重试。");
            } else {
                eprintln!("盘点未启动。请检查示例目录 data/lab.json 后重试。");
            }
        } else {
            eprintln!("未取得盘点回执，请核实原设备，勿重复启动。");
        }
        return ExitCode::FAILURE;
    };
    assert_eq!(
        r,
        Report {
            turns: 1,
            tools: 1,
            exit: Exit::Failed(Failure::Unresolved)
        }
    );
    assert_eq!(
        desk.proposal().unwrap().exit,
        Exit::Failed(Failure::Cancelled)
    );
    assert_eq!(desk.reconcile(), Err(Failure::Unresolved));
    println!("已请求停止，设备结果待核实。");
    ticket.send(Ok(37)).unwrap();
    let count = desk.reconcile().unwrap().unwrap();
    assert_eq!(count, 37);
    assert_eq!(desk.counts(), (1, 1, 1));
    assert_eq!(desk.history().len(), 3);
    assert!(desk.pending_work().is_none());
    println!("原设备确认盘点 {count} 件。任务仍已停止，未重新执行。");
    ExitCode::SUCCESS
}
