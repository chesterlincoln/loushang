//! One writer and one ordered revision chain. The preparation archive keeps
//! its own positions so a work receipt need not depend on the journal version.
mod frames;
mod replay;
use super::{
    Access, Archive, Checkpoint, Error, Id, Journal, Pair, R, Readback, Terminal, index,
    terminal::Record,
};
use crate::ai;
use std::{collections::HashMap, fs::File};

/// A complete prefix, including terminal records. Store separately with the
/// original work, source and root identities. Does not grant access or retry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Revision {
    /// Number of preparations plus terminal records.
    pub number: u32,
    /// Seal of the complete prefix, including the journal header.
    pub seal: Id,
    /// Last preparation in this prefix, or the empty preparation checkpoint.
    pub prepared: Checkpoint,
}

/// Sensitive read-only snapshot. A visible tail may never have been confirmed.
pub struct History {
    read: Readback,
    tip: Revision,
    outcomes: HashMap<Id, Terminal>,
}

impl History {
    /// Last visible revision. Do not promote this to a trusted receipt.
    pub fn observed(&self) -> Revision {
        self.tip
    }

    /// Preparation-only view for the independent work audit.
    pub fn preparations(&self) -> &Readback {
        &self.read
    }

    /// Look up any actual preparation by its complete position.
    /// None means no recorded terminal, not permission to replay.
    pub fn outcome(&self, at: Checkpoint) -> R<Option<&Terminal>> {
        let (site, _, _) = self.read.0.identity(at).map_err(|_| Error::Diverged)?;
        Ok(self.outcomes.get(&site))
    }
}

/// Read the complete visible history after verifying an independently known
/// prefix. This never syncs, resumes, sends, or grants permission to do so.
pub fn inspect_tracked(source: Id, floor: Revision, data: &File, control: &File) -> R<History> {
    let (_locks, history) = reopen(source, floor, data, control, Access::Inspect)?;
    Ok(history)
}

fn reopen(
    source: Id,
    floor: Revision,
    data: &File,
    control: &File,
    access: Access,
) -> R<(Pair, History)> {
    if source == [0; 32] {
        return Err(Error::Invalid);
    }
    let files = Pair::open(data, control, access)?;
    let history = replay::load(source, &files, floor)?;
    Ok((files, history))
}

impl Journal {
    /// Initialize a new gate-owned journal, with the same exclusive roots and
    /// trust requirements as [Self::create]. Save the initial revision before use.
    pub fn create_tracked(source: Id, data: &File, control: &File) -> R<Self> {
        if source == [0; 32] {
            return Err(Error::Invalid);
        }
        let history = Archive::new(source).map_err(Error::Archive)?;
        let mut files = Pair::open(data, control, Access::Create)?;
        let header = index::tracked_header(source, &files).map_err(|_| Error::Unconfirmed)?;
        files
            .establish(Some(&header))
            .map_err(|_| Error::Unconfirmed)?;
        let tip = Revision::origin(&header, history.checkpoint());
        Ok(Self::tracked(files, history, tip))
    }

    /// Re-establish the exact independently approved revision. A new gate
    /// may add new calls only. It cannot complete a missing old terminal.
    pub fn resume_tracked(source: Id, expected: Revision, data: &File, control: &File) -> R<Self> {
        let (mut files, history) = reopen(source, expected, data, control, Access::Resume)?;
        if expected != history.tip {
            return Err(Error::Diverged);
        }
        files.establish(None).map_err(|_| Error::Unconfirmed)?;
        Ok(Self::tracked(files, history.read.0, expected))
    }

    fn tracked(files: Pair, history: Archive, tip: Revision) -> Self {
        Self {
            files,
            history,
            last: tip.prepared,
            fenced: false,
            tracking: Some(Tracking {
                tip,
                active: None,
                issue: None,
            }),
        }
    }

    /// Last successful full revision known to this writer, even after fencing.
    /// Preparation-only journals return None.
    pub fn revision(&self) -> Option<Revision> {
        self.tracking.as_ref().map(|t| t.tip)
    }

    /// Failure to preserve a terminal. Check independently of the run result
    /// and gate fault. None is not proof of a recorded terminal.
    pub fn closure_error(&self) -> Option<Error> {
        self.tracking.as_ref().and_then(|t| t.issue)
    }

    pub(in crate::harness::model_input) fn seen(&self, site: Id) -> bool {
        self.history.has_site(site)
    }

    pub(in crate::harness::model_input) fn unresolved(&mut self) {
        if let Some(track) = &mut self.tracking {
            self.fenced = true;
            track.issue.get_or_insert(Error::Unconfirmed);
        }
    }

    pub(in crate::harness::model_input) fn close_call(
        &mut self,
        site: Id,
        start: Checkpoint,
        notice: R<(ai::Outcome<'_>, &[ai::Transport])>,
    ) -> R<()> {
        if start == self.last {
            return Ok(());
        }
        if self.fenced {
            return Err(Error::Fenced);
        }
        let track = self.tracking.as_mut().ok_or(Error::Mode)?;
        // Fail closed even if the blocking task exits before it can report.
        self.fenced = true;
        track.issue = Some(Error::Unconfirmed);
        let result = track.close(&mut self.files, &self.history, site, start, notice);
        track.issue = result.err();
        self.fenced = result.is_err();
        result
    }
}

pub(super) struct Tracking {
    tip: Revision,
    // Present only while the current writer has unsealed preparations.
    // Reopening an interrupted call never restores this authority.
    active: Option<Checkpoint>,
    issue: Option<Error>,
}

impl Tracking {
    pub(super) fn check_attempt(&self, attempt: u16) -> R<()> {
        if self.active.is_some() == (attempt == 1) {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    pub(super) fn prepare(&mut self, files: &mut Pair, at: Checkpoint, batch: &[u8]) -> R<()> {
        let before = self.tip.prepared;
        let next = frames::commit(files, self.tip, frames::Kind::Input, at, batch)?;
        self.active.get_or_insert(before);
        self.tip = next;
        Ok(())
    }

    fn close(
        &mut self,
        files: &mut Pair,
        history: &Archive,
        site: Id,
        start: Checkpoint,
        notice: R<(ai::Outcome<'_>, &[ai::Transport])>,
    ) -> R<()> {
        let (outcome, attempts) = notice?;
        let group = Group::ending_at(history, self.tip.prepared)?;
        if self.active != Some(start) || !group.matches(start, site, outcome.call_id) {
            return Err(Error::Conflict);
        }
        let bytes = Record::new(site, group.positions, outcome, attempts)?.encode()?;
        let next = frames::commit(
            files,
            self.tip,
            frames::Kind::Terminal,
            self.tip.prepared,
            &bytes,
        )
        .map_err(|_| Error::Unconfirmed)?;
        self.tip = next;
        self.active = None;
        Ok(())
    }
}

// Archive has already checked the entire sequence (site, call, logical
// document and one-based attempt). Derive the group from that authority,
// never from the number of observations supplied by a recorder.
struct Group<'a> {
    site: Id,
    call: &'a str,
    before: Checkpoint,
    positions: Vec<Checkpoint>,
}

impl<'a> Group<'a> {
    fn matches(&self, start: Checkpoint, site: Id, call: &str) -> bool {
        self.before == start && self.site == site && self.call == call
    }

    fn ending_at(history: &'a Archive, at: Checkpoint) -> R<Self> {
        let (site, call, count) = history.identity(at).map_err(|_| Error::Conflict)?;
        let first = at
            .count
            .checked_sub(u32::from(count))
            .ok_or(Error::Conflict)?;
        let before = history.position(first).ok_or(Error::Conflict)?;
        let positions = (first + 1..=at.count)
            .map(|i| history.position(i).ok_or(Error::Conflict))
            .collect::<R<_>>()?;
        Ok(Self {
            site,
            call,
            before,
            positions,
        })
    }
}

#[cfg(test)]
mod tests;
