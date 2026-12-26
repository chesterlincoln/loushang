//! 原宿主在登记派发后断开。新进程只有历史读权，没有派发、执行或接管入口。
#[cfg(target_os = "linux")]
#[path = "work_custody_support/dispatch.rs"]
mod dispatch;
#[cfg(target_os = "linux")]
mod work_custody_support;
#[cfg(target_os = "linux")]
use dispatch::*;
#[cfg(target_os = "linux")]
use loushang::harnesswork::{
    attempts::*,
    custody::{Journal, Key, load},
    rebuild::Mark,
    *,
};
#[cfg(target_os = "linux")]
use std::{
    fs::File,
    io::{Read, Write},
    process::{Command as Process, Stdio},
};
#[cfg(target_os = "linux")]
use work_custody_support::*;

#[cfg(target_os = "linux")]
fn inspect() -> Result<()> {
    // 由可信父进程传入独立的原账本标识和已确认位置，工作身份取自固定的产品任务。
    let mut ledger = [0; 16];
    let mut sequence = [0; 8];
    let mut digest = [0; 32];
    let mut pipe = std::io::stdin().lock();
    pipe.read_exact(&mut ledger)?;
    pipe.read_exact(&mut sequence)?;
    pipe.read_exact(&mut digest)?;
    let key = Key {
        ledger,
        work: inventory().work,
    };
    let floor = Mark {
        ledger,
        work: key.work.clone(),
        sequence: u64::from_le_bytes(sequence),
        digest,
    };
    let past = load(
        &key,
        Some(&floor),
        &File::open("data")?,
        &File::open("control")?,
    )?;
    let view = past.view()?;
    let attempt = past.find("count-item").ok_or("缺盘点意图")?;
    if view.lifecycle().dispatched.as_ref() != Some(attempt)
        || view.progress() != &Progress::Pending(attempt.clone())
    {
        return Err("盘点进度与预期不符，停止并核实".into());
    }
    println!("派发已登记，执行方是否接收、盘点结果均待核实。保留原责任，不重发。");
    Ok(())
}
#[cfg(target_os = "linux")]
fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("inspect") {
        return inspect();
    }
    let (root, data, index) = locations()?;
    let plan = inventory();
    let mut book = Ledger::new(plan.work.scope.clone())?;
    let key = Key {
        ledger: book.archive_id(),
        work: plan.work.clone(),
    };
    // 单个受控任务，已预留来源和产品核实位置。任何失败立即阻断后续交接。
    let mut j = Journal::reserve(&mut book, &key, &data, &index)?;
    let source = Evidence::new(Sample::default());
    let (_, _, last) = dispatch(&mut book, &mut j, &source)?;
    // 只演示交接不明的截止点。实际交接还需原执行方及现行授权。
    drop((j, book));
    let mut child = Process::new(std::env::current_exe()?)
        .arg("inspect")
        .current_dir(root.path())
        .stdin(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stdin.take().ok_or("未建立核实通道")?;
    let sent = pipe
        .write_all(&last.ledger)
        .and_then(|()| pipe.write_all(&last.sequence.to_le_bytes()))
        .and_then(|()| pipe.write_all(&last.digest));
    drop(pipe);
    let status = child.wait()?;
    sent?;
    if !status.success() {
        return Err("冷读失败，请核实原工作".into());
    }
    Ok(())
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("本示例仅支持 Linux 本机保管。");
}
