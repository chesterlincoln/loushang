//! 仅由已核准模型、账号、实际地址和正文范围的受信宿主私有装配一次。
use super::ai::{
    Adapter, CallError, CallOptions, Outcome, Output, Prepared, Recorder, Request, Transport,
};
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::AcqRel, Ordering::Acquire},
};

/// Revocation is permanent. Dropping this handle closes all option clones.
#[must_use]
pub(super) struct Controller(Arc<AtomicUsize>);

// The top bit makes closing and counting a single decision. No wait or
// user callback is performed while changing this value.
const CLOSED: usize = 1 << (usize::BITS - 1);
impl Controller {
    /// Stop new borrows. Returns outstanding borrows as of this operation,
    /// not the number of calls, deliveries, or pending remote operations.
    #[must_use]
    pub(super) fn close(&self) -> usize {
        self.0.fetch_or(CLOSED, AcqRel) & !CLOSED
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

struct Borrow<'a>(&'a AtomicUsize);
impl Drop for Borrow<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, AcqRel);
    }
}

struct Protected<T: ?Sized> {
    inner: Arc<T>,
    state: Arc<AtomicUsize>,
}
impl<T: ?Sized> Protected<T> {
    fn enter(&self) -> Result<Borrow<'_>, CallError> {
        self.state
            .try_update(AcqRel, Acquire, |value| {
                (value < CLOSED - 1).then(|| value + 1)
            })
            .map_err(|_| CallError::Cancelled)?;
        Ok(Borrow(&self.state))
    }
}

/// Protect the explicit transport and any recorder together. The caller must
/// keep options private and use them only with the originally approved scope.
/// Capability queries and completion metadata remain available after close.
pub(super) fn protect(mut opts: CallOptions) -> Result<(CallOptions, Controller), CallError> {
    let inner = opts.adapter.take().ok_or(CallError::InvalidInput)?;
    let state = Arc::new(AtomicUsize::new(0));
    opts.adapter = Some(Arc::new(Protected {
        inner,
        state: state.clone(),
    }));
    if let Some(inner) = opts.recorder.take() {
        opts.recorder = Some(Arc::new(Protected {
            inner,
            state: state.clone(),
        }));
    }
    Ok((opts, Controller(state)))
}

#[async_trait::async_trait]
impl Adapter for Protected<dyn Adapter> {
    fn supports_assistant_text(&self) -> bool {
        self.inner.supports_assistant_text()
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let _permit = self.enter()?;
        self.inner.prepare(r)
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        let _permit = self.enter()?;
        self.inner.send(v, out).await
    }
}

#[async_trait::async_trait]
impl Recorder for Protected<dyn Recorder> {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        let _permit = self.enter()?;
        self.inner.record(p).await
    }
    async fn record_attempt(&self, r: Request<'_>, p: Prepared<'_>) -> Result<(), CallError> {
        let _permit = self.enter()?;
        self.inner.record_attempt(r, p).await
    }
    fn finished_with_transport(&self, o: Outcome<'_>, attempts: &[Transport]) {
        // Preserve the original terminal recipient even after new borrows stop.
        self.inner.finished_with_transport(o, attempts);
    }
    fn finished(&self, o: Outcome<'_>) {
        self.inner.finished(o);
    }
}
#[cfg(test)]
mod boundary {
    use super::*;
    use std::{sync::Barrier, thread};

    #[test]
    fn last_slot_and_saturation() {
        let gate = Protected {
            state: Arc::new(AtomicUsize::new(CLOSED - 2)),
            inner: Arc::new(()),
        };
        let control = Controller(gate.state.clone());
        let last = gate.enter().unwrap();
        assert!(matches!(gate.enter(), Err(CallError::Cancelled)));
        assert_eq!(gate.state.load(Acquire), CLOSED - 1);
        drop(last);
        assert_eq!(gate.state.load(Acquire), CLOSED - 2);
        let again = gate.enter().unwrap();
        assert_eq!(control.close(), CLOSED - 1);
        assert_eq!(gate.state.load(Acquire), usize::MAX);
        assert!(matches!(gate.enter(), Err(CallError::Cancelled)));
        drop(again);
        assert_eq!(control.close(), CLOSED - 2);
    }

    #[test]
    fn racing_admission_release_and_close() {
        for _ in 0..32 {
            let gate = Protected {
                state: Arc::new(AtomicUsize::new(0)),
                inner: Arc::new(()),
            };
            let control = Controller(gate.state.clone());
            let old = gate.enter().unwrap();
            let start = Barrier::new(4);
            thread::scope(|scope| {
                let try_enter = || {
                    start.wait();
                    gate.enter()
                };
                let one = scope.spawn(try_enter);
                let two = scope.spawn(try_enter);
                let release = scope.spawn(|| {
                    start.wait();
                    drop(old);
                });
                start.wait();
                let count = control.close();
                let mut kept = vec![];
                for result in [one.join().unwrap(), two.join().unwrap()] {
                    match result {
                        Ok(borrow) => kept.push(borrow),
                        Err(err) => assert_eq!(err, CallError::Cancelled),
                    }
                }
                // Both successful racers are still held. Only the old one may have left.
                assert!((kept.len()..=kept.len() + 1).contains(&count));
                release.join().unwrap();
                assert_eq!(control.close(), kept.len());
                while kept.pop().is_some() {
                    assert_eq!(control.close(), kept.len());
                }
                assert_eq!(control.close(), 0);
                assert!(matches!(gate.enter(), Err(CallError::Cancelled)));
            });
        }
    }
}
