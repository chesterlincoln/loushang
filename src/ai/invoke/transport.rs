//! Each call owns its observations. No transport, callback or wakeup runs under this lock.
use std::sync::Mutex;

/// A trusted adapter's observation for **one** attempt, never a delivery receipt.
///
/// Do not infer permission to retry, a completed upload, execution or billing.
/// Preserve unknown and conflicting reports when reconciling a call.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    /// No report at the cutoff. This includes silent adapters and attempts without a send.
    Unknown,
    /// The adapter failed locally before handing the request to the transport.
    LocalFailure,
    /// The transport reported a connection establishment failure.
    ConnectFailed,
    /// A non-HTTP response was observed.
    Response,
    /// The HTTP status was observed, even if the body was incomplete.
    HttpStatus(u16),
    /// Invalid or mutually inconsistent reports. Never pick a winner.
    Conflict,
}

impl Transport {
    fn merge(self, fact: Self) -> Self {
        match fact {
            Self::Unknown | Self::HttpStatus(0..=99 | 1000..) => Self::Conflict,
            _ if self == Self::Unknown || self == fact => fact,
            _ => Self::Conflict,
        }
    }
}

// Allocate only the preflight-approved number of slots. On stream drop, the
// worker may still be inside send, so take ownership before publishing Finished.
pub(super) struct Observations(Mutex<Option<Vec<Transport>>>);

impl Observations {
    pub(super) fn new(limit: u16) -> Self {
        Self(Mutex::new(Some(vec![
            Transport::Unknown;
            usize::from(limit)
        ])))
    }

    pub(super) fn report(&self, attempt: u16, fact: Transport) {
        let mut state = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slots) = state.as_mut() {
            // Only the SDK creates an Output, for a one-based, admitted attempt.
            let slot = &mut slots[usize::from(attempt - 1)];
            *slot = slot.merge(fact);
        }
    }

    pub(super) fn seal(&self) -> Vec<Transport> {
        self.0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
            .unwrap_or_default()
    }
}
