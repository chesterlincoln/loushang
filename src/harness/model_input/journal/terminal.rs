//! A terminal record is a candidate until the journal verifies its links
//! against the original preparation chain and binds it to a revision.
mod wire;

use super::super::valid_notice;
use super::{Checkpoint, Error, Id, R, Revision, archive};
use crate::ai;

pub(super) const LIMIT: usize = 4096;

/// The original SDK observation for a sampling with at least one preparation.
/// This does not establish delivery, commit of a reply or permission to retry.
#[derive(Clone)]
pub struct Terminal {
    record: Record,
    revision: Revision,
}

impl Terminal {
    /// All actual preparations in attempt order, including unconfirmed ones.
    pub fn preparations(&self) -> &[Checkpoint] {
        &self.record.refs
    }

    /// The result and last known usage. Missing counters remain absent.
    pub fn outcome(&self) -> ai::Outcome<'_> {
        ai::Outcome {
            call_id: &self.record.call,
            attempts: self.record.attempts.len() as u16,
            result: self.record.result.clone(),
            usage: &self.record.usage,
        }
    }

    /// Slot zero is attempt one. A final attempt that ended before append
    /// contributes one extra Unknown slot and no preparation.
    pub fn attempts(&self) -> &[ai::Transport] {
        &self.record.attempts
    }

    /// The revision containing this terminal record, possibly before the tip.
    pub fn revision(&self) -> Revision {
        self.revision
    }
}

#[derive(Clone)]
pub(super) struct Record {
    site: Id,
    refs: Vec<Checkpoint>,
    call: String,
    result: Result<ai::Stop, ai::CallError>,
    attempts: Vec<ai::Transport>,
    usage: ai::Usage,
}

impl Record {
    pub(super) fn new(
        site: Id,
        refs: Vec<Checkpoint>,
        out: ai::Outcome<'_>,
        attempts: &[ai::Transport],
    ) -> R<Self> {
        if site == [0; 32] || !valid_notice(&out, attempts) || !valid_refs(&refs, &out, attempts) {
            return Err(Error::Conflict);
        }
        Ok(Self {
            site,
            refs,
            call: out.call_id.into(),
            result: out.result,
            attempts: attempts.into(),
            usage: out.usage.clone(),
        })
    }

    pub(super) fn matches(&self, site: Id, refs: &[Checkpoint], call: &str) -> bool {
        self.site == site && self.refs == refs && self.call == call
    }

    pub(super) fn finish(self, revision: Revision) -> Terminal {
        Terminal {
            record: self,
            revision,
        }
    }
}

fn valid_refs(refs: &[Checkpoint], out: &ai::Outcome<'_>, attempts: &[ai::Transport]) -> bool {
    let suffix_ok = match attempts.get(refs.len()..) {
        Some([]) => true,
        Some([ai::Transport::Unknown]) => out.result.is_err(),
        _ => false,
    };
    suffix_ok
        && !refs.is_empty()
        && refs
            .iter()
            .all(|at| (1..=archive::MAX_BATCHES).contains(&(at.count as usize)))
        && refs
            .windows(2)
            .all(|pair| pair[1].count == pair[0].count + 1)
}

#[cfg(test)]
mod tests;
