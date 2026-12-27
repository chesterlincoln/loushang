use std::{
    io,
    sync::{Arc, Weak},
    thread,
};
use tokio::{
    runtime::{self, Handle},
    task::JoinHandle,
};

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
        Ok(Self::execute(&rt, job))
    }

    pub(super) fn execute<F: Future>(
        rt: &runtime::Runtime,
        job: impl FnOnce(Self) -> F,
    ) -> F::Output {
        let active = Arc::new(());
        let worker = Self {
            thread: thread::current().id(),
            runtime: rt.handle().id(),
            alive: Arc::downgrade(&active),
        };
        rt.block_on(async move { job(worker).await })
    }

    pub(super) fn current(&self) -> Option<Handle> {
        let handle = Handle::try_current().ok()?;
        self.alive.upgrade()?;
        (handle.id() == self.runtime && self.thread == thread::current().id()).then_some(handle)
    }
}

// A failed thread launch can leave the closure queued. Transfer the guard
// only after spawn returns, so a late worker cannot touch a rejected job.
pub(super) fn dispatch<T: Send + 'static, R: Send + 'static, F: FnOnce(T) -> R + Send + 'static>(
    pool: Handle,
    guard: T,
    run: F,
) -> Option<JoinHandle<Option<R>>> {
    let (give, receive) = tokio::sync::oneshot::channel::<(T, F)>();
    let job = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pool.spawn_blocking(move || receive.blocking_recv().ok().map(|(guard, run)| run(guard)))
    }))
    .ok()?;
    give.send((guard, run)).ok()?;
    Some(job)
}

// No handoff, task cancellation and panic all mean no decision. A caller must
// retain its failure state until it receives the actual worker result.
pub(super) async fn receive<R>(job: &mut JoinHandle<Option<R>>) -> Option<R> {
    job.await.ok().flatten()
}
