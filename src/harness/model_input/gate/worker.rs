use std::{
    io,
    sync::{Arc, Weak},
    thread,
};
use tokio::runtime::{self, Handle};

/// Run one workflow on a dedicated host thread. No UI, supervisor tasks or
/// other sessions on this runtime. The host owns admission and the thread.
#[derive(Clone)]
pub struct Worker {
    thread: thread::ThreadId,
    runtime: runtime::Id,
    alive: Weak<()>,
}

impl Worker {
    /// Run one job to completion outside any existing Tokio context. Keep
    /// admission, cancellation and watchdogs off this thread. Inside the job
    /// open the session and journal, run, retire and inspect before returning.
    pub fn run<F: Future>(job: impl FnOnce(Self) -> F) -> io::Result<F::Output> {
        if Handle::try_current().is_ok() {
            return Err(io::Error::other("dedicated non-runtime thread required"));
        }
        let rt = runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let active = Arc::new(());
        let worker = Self {
            thread: thread::current().id(),
            runtime: rt.handle().id(),
            alive: Arc::downgrade(&active),
        };
        rt.block_on(async move { Ok(job(worker).await) })
    }

    pub(super) fn current(&self) -> Option<Handle> {
        let handle = Handle::try_current().ok()?;
        self.alive.upgrade()?;
        (handle.id() == self.runtime && self.thread == thread::current().id()).then_some(handle)
    }
}
