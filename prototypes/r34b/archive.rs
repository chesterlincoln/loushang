//! Trusted host. A private home for one simulated archive.
use loushang::harness::{
    Disposition::Succeeded,
    Error,
    custody::lab::{Lab, Route},
    execution_audit::{SessionRecord::Settled, Status::AwaitingCleanup},
};
use std::{fs::File, io::Write};

fn archive() -> Result<u64, Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let root = home.path();
    let fresh = Lab::approve(root, Route::Archive)?;
    let id = fresh.id().to_owned();
    fresh.dispatch()?;

    let host = Lab::open(root)?;
    let position = recover(host, File::open(root.join("owner"))?, &id)?;
    home.close()?;
    Ok(position)
}

fn recover(host: Lab, owner: File, id: &str) -> Result<u64, Error> {
    let reader = host.observer();
    let executor = host.executor(owner)?;
    host.tick()?;
    let interim = reader.lookup(id)?;
    if interim.execution.executor != AwaitingCleanup(Succeeded)
        || executor.settle(id) != Err(Error::State)
    {
        return Err(Error::Conflict);
    }
    host.tick()?;
    let position = executor.settle(id)?;
    verify(reader.lookup(id)?, position)
}

fn verify(result: loushang::harness::custody::Report, position: u64) -> Result<u64, Error> {
    if result.receipt != Some(position) || result.execution.session != Settled(Succeeded) {
        return Err(Error::Conflict);
    }
    Ok(position)
}

fn report(position: u64) -> std::io::Result<()> {
    let mut out = std::io::stdout().lock();
    writeln!(out, "归档结束时，清理待核实，未签认。")?;
    writeln!(out, "清理后原执行方签认，按原号查到第 {position} 条。")?;
    out.flush()?;
    Ok(())
}

fn main() -> std::process::ExitCode {
    match archive().and_then(|n| Ok(report(n)?)) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => std::process::ExitCode::FAILURE,
    }
}
