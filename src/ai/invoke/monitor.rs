//! Bounded per-call status for readers without access to the request.
use super::{CallError, Stage, Trace, Usage};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::mpsc;

/// A read-only handle. It neither drives the stream nor holds a transport alive.
#[derive(Clone)]
pub struct CallMonitor(Arc<Mutex<CallSnapshot>>);

/// Latest status, not a durable record. Only Finished represents confirmation.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct CallSnapshot {
    pub call_id: String,
    /// Attempt already started. A planned retry does not increase this value.
    pub attempt: u16,
    pub max_attempts: u16,
    pub stage: Stage,
    /// The SDK observed the end of its worker before confirming this call.
    /// False before confirmation and after abandonment, even if the worker
    /// later exits. Neither value proves remote execution or full cleanup.
    pub worker_joined: bool,
    pub usage: Usage,
    /// Rejected trace publications, including a closed or full subscriber.
    pub dropped_traces: u32,
}

#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RetryPlan {
    pub next_attempt: u16,
    /// Planned backoff, not the remaining wait.
    pub delay: Duration,
    pub reason: CallError,
}

impl CallSnapshot {
    pub fn retry(&self) -> Option<RetryPlan> {
        if self.stage != Stage::Retry || self.attempt >= self.max_attempts {
            return None;
        }
        Some(RetryPlan {
            next_attempt: self.attempt + 1,
            delay: retry_delay(self.attempt),
            reason: CallError::Unavailable,
        })
    }
}

pub(super) fn retry_delay(previous: u16) -> Duration {
    Duration::from_millis(50 * u64::from(previous))
}

impl CallMonitor {
    pub(super) fn new(id: &str, max_attempts: u16) -> Self {
        Self(Arc::new(Mutex::new(CallSnapshot {
            call_id: id.to_owned(),
            attempt: 1,
            max_attempts,
            stage: Stage::Preparing,
            worker_joined: false,
            usage: Usage::default(),
            dropped_traces: 0,
        })))
    }

    /// Obtain a detached copy. Intermediate transitions may be skipped.
    pub fn snapshot(&self) -> CallSnapshot {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(super) fn usage(&self, usage: &Usage) {
        let mut s = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !matches!(s.stage, Stage::Finished(_)) {
            s.usage.clone_from(usage);
        }
    }
}

// A terminal update carries the evidence for both fields in the snapshot.
pub(super) struct Update {
    pub stage: Stage,
    pub worker_joined: bool,
}

// One publisher drains all reserved slots in transition order. Drop can race
// the worker or even run from a subscriber's waker. Never wake it under lock.
// At most nine transitions per call (three attempts, two retries, one finish).
#[derive(Default)]
pub(super) struct Delivery(Mutex<Pending>);

#[derive(Default)]
struct Pending {
    sending: bool,
    slots: VecDeque<(mpsc::OwnedPermit<Trace>, Trace)>,
}

impl Delivery {
    pub(super) fn publish(
        &self,
        monitor: &CallMonitor,
        tx: Option<&mpsc::Sender<Trace>>,
        update: Update,
    ) {
        if self.enqueue(monitor, tx, update) {
            self.flush();
        }
    }

    fn enqueue(
        &self,
        monitor: &CallMonitor,
        tx: Option<&mpsc::Sender<Trace>>,
        update: Update,
    ) -> bool {
        let mut state = monitor.0.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(state.stage, Stage::Finished(_)) {
            return false;
        }
        let stage = update.stage;
        state.worker_joined = update.worker_joined;
        if stage == Stage::Preparing && state.stage == Stage::Retry {
            state.attempt += 1;
        }
        state.stage = stage.clone();
        let Some(tx) = tx else {
            return false;
        };
        let Ok(slot) = tx.clone().try_reserve_owned() else {
            state.dropped_traces += 1;
            return false;
        };
        let event = Trace {
            call_id: state.call_id.clone(),
            attempt: state.attempt,
            stage,
        };
        let mut pending = self.0.lock().unwrap_or_else(|e| e.into_inner());
        pending.slots.push_back((slot, event));
        !std::mem::replace(&mut pending.sending, true)
    }

    fn flush(&self) {
        loop {
            let mut pending = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let Some((slot, event)) = pending.slots.pop_front() else {
                pending.sending = false;
                return;
            };
            drop(pending);
            slot.send(event);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abandonment_between_reservation_and_publication_keeps_the_terminal_last() {
        let monitor = CallMonitor::new("id", 2);
        let delivery = Delivery::default();
        let (tx, mut rx) = mpsc::channel(3);
        assert!(delivery.enqueue(
            &monitor,
            Some(&tx),
            Update {
                stage: Stage::Sending,
                worker_joined: false
            }
        ));
        let stop = Stage::Finished(Err(CallError::Cancelled));
        std::thread::scope(|s| {
            s.spawn(|| {
                delivery.publish(
                    &monitor,
                    Some(&tx),
                    Update {
                        stage: Stage::Finished(Err(CallError::Cancelled)),
                        worker_joined: false,
                    },
                )
            });
        });
        assert_eq!(monitor.snapshot().stage, stop);
        assert!(rx.try_recv().is_err());
        delivery.publish(
            &monitor,
            Some(&tx),
            Update {
                stage: Stage::Retry,
                worker_joined: false,
            },
        );
        assert!(!monitor.snapshot().worker_joined);
        monitor.usage(&Usage {
            input: Some(99),
            ..Default::default()
        });
        delivery.flush();
        assert_eq!(rx.try_recv().unwrap().stage, Stage::Sending);
        assert_eq!(rx.try_recv().unwrap().stage, stop);
        assert!(rx.try_recv().is_err());
        assert_eq!(monitor.snapshot().usage, Usage::default());
    }
}
