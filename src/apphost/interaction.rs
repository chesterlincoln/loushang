//! The local interaction result and presentation share one source of truth.
use super::{Client, Error, Phase};
use crate::harness::work::Stage;

/// A point-in-time reading for the current writer, before application shutdown.
/// Neither a durable delivery receipt nor permission to start another operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum InteractionEnd {
    /// The current instance is ready, including a newly opened idle session.
    Ready,
    /// The last turn finished with no pending change in the work projection.
    Finished,
    /// Not eligible for a normal interaction exit. Consult the current view.
    Incomplete,
}

pub(super) enum Notice {
    Ready,
    Finished,
    Message(String),
}

impl From<&str> for Notice {
    fn from(text: &str) -> Self {
        Self::Message(text.into())
    }
}

impl Notice {
    pub(super) fn label(&self) -> &str {
        match self {
            Self::Ready => "就绪",
            Self::Finished => "本轮已结束",
            Self::Message(label) => label,
        }
    }

    fn classify(&self, phase: &Phase, stage: Stage) -> InteractionEnd {
        if *phase != Phase::Idle || !matches!(stage, Stage::Open | Stage::Verified) {
            return InteractionEnd::Incomplete;
        }
        match self {
            Self::Ready => InteractionEnd::Ready,
            Self::Finished => InteractionEnd::Finished,
            Self::Message(_) => InteractionEnd::Incomplete,
        }
    }
}

impl Client {
    /// Read the end state after stopping new input and draining accepted requests.
    /// Pass the last observed cursor or zero. This may synchronously inspect work.
    /// Reject observers, old writers, closed sessions and future cursors.
    /// Always shut down the host separately, even when this returns an error.
    pub fn interaction_end(&self, after: u64) -> Result<InteractionEnd, Error> {
        let state = self.owner()?;
        state.verify()?;
        state.cursor_after(after)?;
        let end = state.status.classify(&state.phase, state.work().stage);
        state.verify()?;
        Ok(end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presentation_cannot_authorize_a_clean_exit() {
        for phase in [
            Phase::Idle,
            Phase::Pending(2),
            Phase::Running,
            Phase::Stopping,
            Phase::Fault,
            Phase::Unresolved,
            Phase::Closed,
        ] {
            for stage in [Stage::Open, Stage::Verified, Stage::Changed, Stage::Stale] {
                for label in ["就绪", "本轮已结束", "其他提示"] {
                    assert_eq!(
                        Notice::from(label).classify(&phase, stage),
                        InteractionEnd::Incomplete
                    );
                }
                for (notice, normal) in [
                    (Notice::Ready, InteractionEnd::Ready),
                    (Notice::Finished, InteractionEnd::Finished),
                ] {
                    let expected = if phase == Phase::Idle
                        && !matches!(stage, Stage::Changed | Stage::Stale)
                    {
                        normal
                    } else {
                        InteractionEnd::Incomplete
                    };
                    assert_eq!(notice.classify(&phase, stage), expected);
                }
            }
        }
    }
}
