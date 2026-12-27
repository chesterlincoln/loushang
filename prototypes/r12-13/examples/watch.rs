//! 慢读者暂停期间任务仍然执行。先用快照刷新，再跳过已经显示的旧事件。
#[path = "../shift.rs"]
pub mod shift;
use loushang::{
    agent::{self, EntryPoint, Exit, Phase},
    ai::Cancellation,
};
use shift::{Desk, Gate, LIMIT, Screen};
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    host.detail = true;
    let (driver, mut monitor) =
        agent::observe(&mut host, LIMIT, Cancellation::new(), EntryPoint::Run);
    let _ready = monitor.next().await;
    gate.release.notify_one();
    let report = driver.await;

    let mut view = Screen::default();
    let mut out = io::stdout().lock();
    let mut last = None;
    while let Some(event) = view.advance(&mut monitor).await {
        last = Some(event.phase);
    }
    if view.missing > 0 {
        writeln!(out, "进度有缺口，已刷新快照。")?;
    }
    if last != Some(Phase::Finished(Exit::Complete)) || report.exit != Exit::Complete {
        return Err(io::Error::other(format!("请核实运行结果 {report:?}")));
    }
    writeln!(out, "本次运行完成。宿主确认读取 {} 个库区。", host.reads)?;
    out.flush()
}
