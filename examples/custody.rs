#[path = "../scripts/tool-consumer/custody/host.rs"]
mod host;
use host::{Host, ProductPort, complete, run};
use loushang::{
    agent::Failure,
    harness::{
        Disposition::Succeeded,
        Error,
        custody::{Custody, Recorder},
        execution_audit::{Fact, SessionRecord, Status},
    },
};
use std::{io::Write, process::ExitCode};

async fn archive(root: &std::path::Path) -> Option<()> {
    let mut h = Host::new(root)?;
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).ok()?;
    let recorder = book.recorder(h.owner()?).ok()?;
    let execute = || complete(&recorder);
    let mut product = ProductPort {
        worker: Some(&execute),
        ..Default::default()
    };
    let out = run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
        .await
        .ok()?;
    (!out.failed && product.deliveries == 1).then_some(())?;
    verify_online(&book, &h.proposal.job.id, &recorder).ok()?;
    h.gate.finish().ok()
}

fn verify_online(book: &Custody, id: &str, recorder: &Recorder<'_>) -> Result<(), Error> {
    let report = book.observer().lookup(id)?;
    if recorder.facts()?.last() != Some(&Fact::Cleaned)
        || report.execution.session != (SessionRecord::Online { failed: false })
        || report.receipt.is_none()
    {
        return Err(Error::Conflict);
    }
    Ok(())
}

async fn interrupted(root: &std::path::Path) -> Option<u64> {
    let mut h = Host::with_queue(root, false)?;
    let (book, permit) = Custody::reserve(h.site.clone(), &h.proposal, &h.gate, |_| true).ok()?;
    let mut product = ProductPort::default();
    // The original service did not reply. Never run the archive a second time.
    if run(permit, &mut h.writer, &mut h.ui, &h.call, &mut product)
        .await
        .err()
        != Some(Failure::Unresolved)
        || product.deliveries != 1
    {
        return None;
    }
    drop(h.writer);
    drop(book);
    let id = h.proposal.job.id.clone();
    let service = Custody::open(h.site.clone(), h.proposal.job, |_| true).ok()?;
    let position = recover(service, &h.site.owner, &id).ok()?;
    h.gate.finish().ok()?;
    Some(position)
}

fn recover(book: Custody, owner: &std::path::Path, id: &str) -> Result<u64, Error> {
    // Only the executor supplies these confirmations. This demo simulates
    // independent evidence, including the interval before resources are free.
    let file = || std::fs::File::open(owner).map_err(|_| Error::Io);
    let worker = book.recorder(file()?)?;
    worker.started()?;
    worker.finished(Succeeded)?;
    let signer = book.executor(file()?)?;
    verify_cleanup(&book, id, &signer)?;
    worker.cleaned()?;
    confirm(&book, id, signer)
}

fn confirm(
    book: &Custody,
    id: &str,
    signer: loushang::harness::custody::Executor<'_>,
) -> Result<u64, Error> {
    let position = signer.settle(id)?;
    let report = book.observer().lookup(id)?;
    if report.execution.session != SessionRecord::Settled(Succeeded)
        || report.receipt != Some(position)
    {
        return Err(Error::Conflict);
    }
    Ok(position)
}

fn verify_cleanup(
    book: &Custody,
    id: &str,
    signer: &loushang::harness::custody::Executor<'_>,
) -> Result<(), Error> {
    if signer.settle(id) != Err(Error::State) {
        return Err(Error::Conflict);
    }
    (book.observer().lookup(id)?.execution.executor == Status::AwaitingCleanup(Succeeded))
        .then_some(())
        .ok_or(Error::Conflict)
}

async fn demo() -> Option<u64> {
    let first = tempfile::tempdir().ok()?;
    archive(first.path()).await?;
    first.close().ok()?;
    let second = tempfile::tempdir().ok()?;
    let position = interrupted(second.path()).await?;
    second.close().ok()?;
    Some(position)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    if let Some(position) = demo().await {
        if writeln!(
            std::io::stdout().lock(),
            "演示投递一次，原执行方已确认清理。\n另一次归档结束时，清理待核实，未签认。\n清理后原执行方签认，按原号查到第 {position} 条。"
        )
        .is_ok()
        {
            return ExitCode::SUCCESS;
        }
        let _ = writeln!(std::io::stderr().lock(), "演示已完成，请检查输出设备。");
    } else {
        let _ = writeln!(
            std::io::stderr().lock(),
            "演示未确认，请检查临时目录和运行环境。"
        );
    }
    ExitCode::FAILURE
}
