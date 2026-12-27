//! Ordered, content-free progress. The producer alone owns the sender.
use super::{Control, Exit, Failure, InputKind, Report, ai};
use std::collections::VecDeque;
use tokio::sync::watch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Select the same history precondition as [super::run] or [super::continue_after_reply].
pub enum EntryPoint {
    Run,
    AfterReply,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Progress {
    /// Starts at zero for this run. A jump means older events have expired.
    pub sequence: u64,
    pub turns: u16,
    pub tools: u16,
    pub phase: Phase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Phase {
    Ready,
    Started,
    InputCommitted(InputKind),
    Preparing,
    Sampling,
    /// A display event arrived, without confirmation or content.
    Preview,
    ReplyCommitted(ai::Stop),
    /// The host is being asked to handle a call. Approval may still be pending.
    ToolDispatched,
    /// The host returned. A committed refusal can also be Ok(Continue).
    ToolReturned(Result<Control, Failure>),
    /// A final reply is blocked on current-turn work or new guidance.
    Waiting,
    /// Stopping or accounting for outstanding work before return.
    Settling,
    Finished(Exit),
    /// The driver was dropped. No conclusion about execution or cleanup.
    Abandoned,
}

const RETAINED: usize = 64;

// The current progress always exists, even before the first poll. Historical
// entries form a contiguous suffix so a reader can locate its cursor in O(1).
struct Trail {
    latest: Progress,
    previous: VecDeque<Progress>,
}

impl Trail {
    fn at_or_after(&self, sequence: u64) -> Option<&Progress> {
        let distance = self.latest.sequence.checked_sub(sequence)?;
        if distance == 0 {
            return Some(&self.latest);
        }
        let index = self
            .previous
            .len()
            .saturating_sub(distance.min(RETAINED as u64) as usize);
        self.previous.get(index)
    }

    fn push(&mut self, phase: Phase, counts: Option<&Report>) {
        let mut next = self.latest.clone();
        next.sequence += 1;
        if let Some(report) = counts {
            next.turns = report.turns;
            next.tools = report.tools;
        }
        next.phase = phase;
        if self.previous.len() == RETAINED - 1 {
            self.previous.pop_front();
        }
        self.previous
            .push_back(std::mem::replace(&mut self.latest, next));
    }
}

/// A read-only cursor. Cloning copies the current position, not the driver.
/// Sequence numbers belong to a single run. On a gap, refresh from
/// [Self::snapshot] and suppress older or equal sequence numbers in the
/// display. Later events still arrive through [Self::next]. A snapshot
/// cannot recover expired events or confirm an external action.
#[derive(Clone)]
pub struct RunMonitor {
    rx: watch::Receiver<Trail>,
    next: u64,
}

impl RunMonitor {
    /// Snapshot without advancing the cursor. This may be ahead of unread events.
    pub fn snapshot(&self) -> Progress {
        self.rx.borrow().latest.clone()
    }

    /// Read retained progress from Ready onwards, or None after draining the
    /// closed run. Only the last 64 entries are retained. Cancelling a pending
    /// read leaves the cursor unchanged.
    pub async fn next(&mut self) -> Option<Progress> {
        loop {
            // No borrowed state crosses an await or escapes to the reader.
            if let Some(event) = self.rx.borrow_and_update().at_or_after(self.next).cloned() {
                self.next = event.sequence + 1;
                return Some(event);
            }
            self.rx.changed().await.ok()?;
        }
    }
}

#[derive(Default)]
pub(super) struct Publisher(Option<watch::Sender<Trail>>);

impl Publisher {
    pub(super) fn new() -> (Self, RunMonitor) {
        let (tx, rx) = watch::channel(Trail {
            latest: Progress {
                sequence: 0,
                turns: 0,
                tools: 0,
                phase: Phase::Ready,
            },
            previous: VecDeque::with_capacity(RETAINED - 1),
        });
        (Self(Some(tx)), RunMonitor { rx, next: 0 })
    }

    pub(super) fn counted(&self, phase: Phase, report: &Report) {
        if let Some(tx) = &self.0 {
            tx.send_modify(|trail| trail.push(phase, Some(report)));
        }
    }

    pub(super) fn emit(&self, phase: Phase) {
        if let Some(tx) = &self.0 {
            tx.send_modify(|trail| trail.push(phase, None));
        }
    }

    pub(super) fn finish(mut self, exit: Exit) {
        if let Some(tx) = self.0.take() {
            tx.send_modify(|trail| trail.push(Phase::Finished(exit), None));
        }
    }
}

impl Drop for Publisher {
    fn drop(&mut self) {
        self.emit(Phase::Abandoned);
    }
}
