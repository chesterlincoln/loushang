//! A terminal notification can race a blocking preparation. Keep its one
//! write independent of the gate, the authority and the permission lease.
use super::super::valid_attempt;
use super::Site;
use crate::ai;
use std::sync::{
    Arc, OnceLock, Weak,
    atomic::{AtomicBool, Ordering::SeqCst},
};

/// The authority's private read side for one sampling, including all retries.
/// Holding it does not keep a writer, lease or session alive. This is volatile
/// evidence. Loss of the process does not authorize replay.
pub struct CallReport {
    site: Site,
    state: Arc<State>,
}

/// A point-in-time view. Treat unrecognized variants as unverified.
#[non_exhaustive]
pub enum Observation<'a> {
    /// No complete notification yet. The call might never have started.
    Missing,
    /// A structurally valid SDK notification, not a receipt from the provider.
    Reported {
        /// The logical result and last known usage. Check the call ID against
        /// the original preparations before relying on this observation.
        outcome: ai::Outcome<'a>,
        /// Slot zero is attempt one. A preparation can fail before it is saved.
        attempts: &'a [ai::Transport],
    },
    /// Malformed or duplicate terminal notification. This invalidates the
    /// whole report, unlike [ai::Transport::Conflict] on a single attempt.
    Conflict,
}

pub(super) struct Sender(Weak<State>);

#[derive(Default)]
struct State {
    claimed: AtomicBool,
    conflict: AtomicBool,
    notice: OnceLock<Notice>,
}

struct Notice {
    call: String,
    attempts: Vec<ai::Transport>,
    result: Result<ai::Stop, ai::CallError>,
    usage: ai::Usage,
}

pub(super) fn pair(site: Site) -> (Sender, CallReport) {
    let state = Arc::new(State::default());
    (Sender(Arc::downgrade(&state)), CallReport { site, state })
}

impl CallReport {
    /// The identity assigned by the original authority, scoped to its source.
    pub fn site(&self) -> Site {
        self.site
    }

    /// Read without waiting. An early read can miss a notification or conflict.
    /// For reconciliation wait for the run, recorder use and gate retirement
    /// to finish. Independently check binding, preparation order and failures.
    /// Nothing here proves local commit, remote execution or permission to retry.
    pub fn read(&self) -> Observation<'_> {
        let saved = self.state.notice.get();
        if self.state.conflict.load(SeqCst) {
            return Observation::Conflict;
        }
        let Some(notice) = saved else {
            return Observation::Missing;
        };
        Observation::Reported {
            outcome: ai::Outcome {
                call_id: &notice.call,
                attempts: notice.attempts.len() as u16,
                result: notice.result.clone(),
                usage: &notice.usage,
            },
            attempts: &notice.attempts,
        }
    }
}

impl Sender {
    pub(super) fn finish(&self, outcome: ai::Outcome<'_>, attempts: &[ai::Transport]) {
        let Some(state) = self.0.upgrade() else {
            return;
        };
        // Only the first caller may initialize the cell. A second notification
        // never waits for that initialization or replaces its contents.
        if state.claimed.swap(true, SeqCst) || !valid(&outcome, attempts) {
            state.conflict.store(true, SeqCst);
            return;
        }
        state.notice.get_or_init(|| Notice {
            call: outcome.call_id.into(),
            attempts: attempts.into(),
            result: outcome.result,
            usage: outcome.usage.clone(),
        });
    }
}

fn valid(outcome: &ai::Outcome<'_>, attempts: &[ai::Transport]) -> bool {
    valid_attempt(outcome.call_id, outcome.attempts)
        && usize::from(outcome.attempts) == attempts.len()
        && !attempts
            .iter()
            .any(|fact| matches!(fact, ai::Transport::HttpStatus(0..=99 | 1000..)))
}
