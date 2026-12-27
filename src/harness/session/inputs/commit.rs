//! One session append ties a specific admission to a conversation position.
use super::{Change, Error, Lane, Record, Request, Session, View};
use crate::harness::{Action, State};
use serde::{Deserialize, Serialize};

/// A local history reference. Only the session can pair it with the validated
/// queue. The lane may itself be sensitive even without the original text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InputCommit {
    turn: u64,
    lane: Lane,
    position: u64,
    through: u64,
    digest: [u8; 32],
}

impl InputCommit {
    /// The channel recorded locally, independent of any delivery attempt.
    pub fn lane(&self) -> Lane {
        self.lane
    }
}

impl Session {
    /// Record one previously admitted request at the current reply boundary.
    ///
    /// Use a fresh, verified view and the exact original request. The caller
    /// checks authority, configuration, cancellation, budget and completion
    /// of the reply. Steering takes priority. A completed tool batch admits
    /// only steering. A successful append consumes this boundary.
    ///
    /// Returns a local history position, not a delivery receipt. Reload the
    /// view to see it. After an uncertain write, discard the writer, inspect
    /// the original history and queue, then resume with the trusted checkpoint.
    pub fn commit_input(&mut self, base: &View, request: &Request) -> Result<u64, Error> {
        let now = self.inputs()?;
        if !now.same_snapshot(base) {
            return Err(Error::Stale);
        }
        if !self.ancestry().is_empty() {
            return Err(Error::Version);
        }
        let item = now
            .find(&request.id)
            .filter(|r| &r.request == request)
            .ok_or(Error::Conflict)?;
        let Change::Submit { lane, .. } = item.request.change else {
            return Err(Error::State);
        };
        let commit = InputCommit {
            turn: now.turn.ok_or(Error::State)?,
            lane,
            position: item.position,
            through: now.records().len() as u64,
            digest: now.file.digest,
        };
        now.validate_choice(now.records().len(), &commit)?;
        // Admission errors take precedence over a full log. Replay uses
        // the same boundary rule when planning the recorded transition.
        if !self.allows_input(&commit) {
            return Err(Error::State);
        }
        let receipt = self.append(&uuid::Uuid::new_v4().to_string(), Action::Input(commit))?;
        Ok(receipt.sequence)
    }

    pub(in crate::harness::session) fn allows_input(&self, commit: &InputCommit) -> bool {
        if self.state != State::Running || !self.queue.is_empty() {
            return false;
        }
        match self.log.last().map(|e| &e.action) {
            Some(Action::Assistant { calls, .. }) => calls.is_empty(),
            Some(
                Action::Result { .. }
                | Action::Observe { .. }
                | Action::Decide { approve: false, .. },
            ) => commit.lane == Lane::Steering,
            _ => false,
        }
    }
}

impl View {
    /// First still queued in this lane. Both lanes can have candidates.
    /// This lookup does not grant a scheduling or delivery right.
    pub fn next(&self, lane: Lane) -> Option<&Record> {
        self.candidate(self.records(), lane)
    }

    /// Local history position paired with the exact admission. No execution grant.
    pub fn committed(&self) -> impl Iterator<Item = (u64, &Record)> {
        self.commits
            .iter()
            .map(|&(seq, index)| (seq, &self.records()[index]))
    }

    pub(super) fn sequence(&self, id: &str) -> Option<u64> {
        self.committed()
            .find(|(_, r)| r.request.id == id)
            .map(|(seq, _)| seq)
    }

    fn candidate<'a>(&self, records: &'a [Record], lane: Lane) -> Option<&'a Record> {
        records.iter().find(|r| {
            self.turn == r.turn
                && matches!(r.request.change, Change::Submit { lane: kind, .. } if kind == lane)
                && self.sequence(&r.request.id).is_none()
                && super::withdrawal(records, &r.request.id).is_none()
        })
    }

    fn validate_choice(&self, count: usize, commit: &InputCommit) -> Result<usize, Error> {
        let records = self.records().get(..count).ok_or(Error::State)?;
        let chosen = self
            .candidate(records, Lane::Steering)
            .or_else(|| self.candidate(records, Lane::FollowUp))
            .ok_or(Error::State)?;
        if chosen.position != commit.position
            || self.turn != Some(commit.turn)
            || !matches!(chosen.request.change, Change::Submit { lane, .. } if lane == commit.lane)
        {
            return Err(Error::State);
        }
        // Admission positions are validated as consecutive and one-based.
        Ok(chosen.position as usize - 1)
    }

    pub(super) fn replay_commit(
        &mut self,
        seq: u64,
        count: usize,
        commit: &InputCommit,
    ) -> Result<(), Error> {
        if commit.through != count as u64 || commit.digest != self.file.prefix(count)? {
            return Err(Error::Corrupt);
        }
        let index = self
            .validate_choice(count, commit)
            .map_err(|_| Error::Corrupt)?;
        self.commits.push((seq, index));
        Ok(())
    }
}
