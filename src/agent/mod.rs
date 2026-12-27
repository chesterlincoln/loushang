//! A single model/tool loop. Persistence and policy belong to the host.
use crate::ai::{self, Cancellation};

pub struct Sample {
    pub model: ai::Model,
    pub context: ai::Context,
    /// Cancellation applies to this model call until commit starts. Use a
    /// fresh token per call unless cancellation should span multiple calls.
    pub options: ai::CallOptions,
}

/// Allowance for one drive. The host owns any budget shared across drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Zero skips input delivery and sampling. Cleanup may still be owed.
    pub turns: u16,
    /// Each proposed batch must fit in the unused allowance as a whole.
    /// Zero still allows a text reply.
    pub tools: u16,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            turns: 16,
            tools: 32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Control {
    Continue,
    Stop,
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Failure {
    Storage,
    Unresolved,
    Policy,
    Duplicate,
    Cancelled,
    Model(ai::CallError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exit {
    Complete,
    Truncated,
    Budget,
    Stopped,
    Failed(Failure),
}

/// Settle both counts once against the host's pre-drive balance, even on
/// failure. Reconcile a lost report before issuing any more allowance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Admitted model calls, including failures. Retries within a call share a turn.
    pub turns: u16,
    /// Dispatches to [Host::execute], including refusals and unresolved calls.
    /// The host's per-call records determine which actions actually occurred.
    pub tools: u16,
    pub exit: Exit,
}

/// Each source has its own admission and commit policy in the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InputKind {
    /// System notices, separate from editable input. Never wake an idle host.
    Mailbox,
    /// Corrections to current work, after a full tool batch or final reply.
    Steering,
    /// A new task when no more work is pending after a final reply.
    FollowUp,
}

/// Current-turn work that needs delivery or cleanup. The host
/// keeps ownership across both callbacks, even if the driver is dropped.
#[async_trait::async_trait]
pub trait PendingWork: Send {
    /// Wait until Mailbox or Steering can commit an input. Subscribe and
    /// recheck before sleeping. Ignore progress and follow-ups. Don't claim,
    /// execute, or consume here. Observe cancellation throughout the wait.
    /// On entry and each recheck, if a lost outcome was delivered while
    /// cleanup remains unresolved, return Err(Failure::Unresolved) promptly.
    /// Never wait for a second terminal outcome. Keep the owner for settle.
    /// A successful wake with neither input committed fails as Unresolved.
    async fn wait(&mut self, cancel: &Cancellation) -> Result<(), Failure>;

    /// Close this turn's outstanding work before publication. Keep the
    /// proposed report and any unresolved ownership when cleanup fails.
    /// Bound cleanup independently of the wait. A lost result does not
    /// prove reclamation. Keep the owner if that cannot be verified.
    /// Cancellation requests cleanup and never permits abandoning it.
    /// On error the run reports that failure instead of the proposed exit.
    /// A successful return must account for every command in this turn.
    async fn settle(&mut self, proposed: &Report, cancel: &Cancellation) -> Result<(), Failure>;
}

#[async_trait::async_trait]
pub trait Host: Send {
    /// Some while a command needs cleanup or its terminal result is
    /// still owed. Include early completion until its delivery commits.
    /// Query synchronously without blocking or consuming any records.
    /// Keep an owner outside the driver in case it is dropped.
    /// Never report user shell commands. Hosts that don't support waiting
    /// must keep returning the final result from execute.
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        None
    }

    /// Commit pending inputs from this source, without waiting for new arrivals.
    /// False means the source was empty at this check.
    /// Return true only when the next prepare will include those records.
    /// Keep a recoverable receipt before removing delivered items. Earlier
    /// deliveries stand even if another source fails or the run is cancelled.
    /// The host arbitrates withdrawal by identity before commitment. Recheck
    /// competing current-task input when claiming a follow-up, as each
    /// source check is separate. Mailbox notices are never user-editable.
    async fn accept_input(
        &mut self,
        _kind: InputKind,
        _cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        Ok(false)
    }
    /// Return a snapshot containing only previously committed messages.
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure>;
    /// Recheck the original task's authority immediately before sampling.
    /// Called once after preparation, history scanning and initial cancellation
    /// checks. A cancelled sample may skip this hook. Errors take precedence
    /// over concurrent cancellation and stop before counting or calling AI.
    /// Keep this check bounded, synchronous, local and free of business effects.
    /// Hosts requiring fresh authority must override this method. Wrappers
    /// must forward it explicitly. Never rely on this check for AI retries.
    fn admit_sample(&mut self) -> Result<(), Failure> {
        Ok(())
    }
    /// Display only. This callback may not pause the stream or execute tools.
    fn display(&mut self, _event: ai::Event) {}
    /// Save the ordered proposal atomically, rejecting IDs already used in
    /// this session even if they are absent from the prepared history.
    /// An error stops the drive before dispatching any call in this reply.
    async fn commit(&mut self, reply: &ai::Reply) -> Result<(), Failure>;
    /// Return Continue only once a result (including refusal) has been committed.
    /// A running receipt requires [Host::pending_work] until delivery and
    /// cleanup are resolved. Record each terminal outcome at most once,
    /// through the waiting tool or the mailbox, after checking its identity.
    /// Record each dispatch against the committed proposal. On early exit
    /// distinguish undispatched calls from calls with unknown effects.
    async fn execute(
        &mut self,
        call: &ai::ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure>;
}

mod drive;
pub use drive::{continue_after_reply, run};

mod monitor;
pub use drive::observe;
pub use monitor::{EntryPoint, Phase, Progress, RunMonitor};
