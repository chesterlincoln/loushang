//! A single model/tool loop. Persistence and policy belong to the host.
use crate::ai::{self, Cancellation};

pub struct Sample {
    pub model: ai::Model,
    pub context: ai::Context,
    /// Cancellation applies to this model call until commit starts. Use a
    /// fresh token per call unless cancellation should span multiple calls.
    pub options: ai::CallOptions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub turns: u16,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub turns: u16,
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

#[async_trait::async_trait]
pub trait Host: Send {
    /// Commit pending inputs from this source, without waiting for new arrivals.
    /// False means the source was empty at this check.
    /// Return true only when the next prepare will include those records.
    /// Keep a recoverable receipt before removing delivered items. Earlier
    /// deliveries stand even if another source fails or the run is cancelled.
    async fn accept_input(
        &mut self,
        _kind: InputKind,
        _cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        Ok(false)
    }
    /// Return a snapshot containing only previously committed messages.
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure>;
    /// Display only. This callback may not pause the stream or execute tools.
    fn display(&mut self, _event: ai::Event) {}
    /// Atomically reject IDs already used in this session before any execution.
    async fn commit(&mut self, reply: &ai::Reply) -> Result<(), Failure>;
    /// Return Continue only once a result (including refusal) has been committed.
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
