//! Per-operation access to a trusted adapter and its optional recording policy.
//! The worker keeps the original turn. Only this run sees these wrappers.
use super::{Error, Inner, Scope, Task, Turn};
use crate::ai::{Adapter, CallError, Outcome, Output, Prepared, Recorder, Request};
use serde_json::Value;
use std::sync::{Arc, Mutex, Weak};

#[derive(Clone)]
struct Permit {
    service: Weak<Mutex<Inner>>,
    task: Task,
}

impl Permit {
    // Sample permission under the service lock, never hold it over a callback.
    fn check(&self) -> Result<(), CallError> {
        let service = self.service.upgrade().ok_or(CallError::Cancelled)?;
        let state = service.lock().map_err(|_| CallError::Cancelled)?;
        if self.task.running(&state) {
            Ok(())
        } else {
            Err(CallError::Cancelled)
        }
    }
}

struct Checked<T: ?Sized> {
    permit: Permit,
    target: Arc<T>,
}

#[async_trait::async_trait]
impl Adapter for Checked<dyn Adapter> {
    fn supports_assistant_text(&self) -> bool {
        self.target.supports_assistant_text()
    }

    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        self.permit.check()?;
        self.target.prepare(request)
    }

    async fn send(&self, body: &Value, output: &Output) -> Result<(), CallError> {
        self.permit.check()?;
        self.target.send(body, output).await
    }
}

#[async_trait::async_trait]
impl Recorder for Checked<dyn Recorder> {
    async fn record(&self, request: Prepared<'_>) -> Result<(), CallError> {
        self.permit.check()?;
        self.target.record(request).await
    }

    async fn record_attempt(
        &self,
        logical: Request<'_>,
        prepared: Prepared<'_>,
    ) -> Result<(), CallError> {
        self.permit.check()?;
        self.target.record_attempt(logical, prepared).await
    }

    fn finished_with_transport(&self, outcome: Outcome<'_>, facts: &[crate::ai::Transport]) {
        self.target.finished_with_transport(outcome, facts);
    }

    fn finished(&self, outcome: Outcome<'_>) {
        // Internal cleanup for the original recipient, including after a denial.
        self.target.finished(outcome);
    }
}

impl Inner {
    pub(super) fn task_turn(
        &self,
        service: &Arc<Mutex<Inner>>,
        task: &Task,
    ) -> Result<Turn, Error> {
        let mut turn = self.worker.as_ref().ok_or(Error::Unavailable)?.turn.clone();
        let options = &mut turn.options;
        options.cancellation = task.cancel.as_ref().clone();
        if matches!(self.binding, Scope::Guarded { .. }) {
            let permit = Permit {
                service: Arc::downgrade(service),
                task: task.clone(),
            };
            let target = options.adapter.take().ok_or(Error::Denied)?;
            options.adapter = Some(Arc::new(Checked {
                permit: permit.clone(),
                target,
            }));
            if let Some(target) = options.recorder.take() {
                options.recorder = Some(Arc::new(Checked { permit, target }));
            }
        }
        Ok(turn)
    }
}
