//! Admission, local commitment and withdrawal. A trusted controller checks authority before
//! each access, including lookups and retries. Never feed this file to a model.
use super::{Binding, Error, Session};
#[cfg(test)]
mod allocation;
mod commit;
mod drive;
pub(in crate::harness) use drive::Delivery;
pub use drive::{Inbox, Queued, create_first_with_inputs};
mod journal;
use crate::agent::InputKind;
pub use commit::InputCommit;
use journal::Envelope;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Only these user channels are editable. Mailbox belongs to the system.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Lane {
    Steering,
    FollowUp,
}

impl TryFrom<InputKind> for Lane {
    type Error = Error;
    fn try_from(kind: InputKind) -> Result<Self, Error> {
        match kind {
            InputKind::Mailbox => Err(Error::Denied),
            InputKind::Steering => Ok(Self::Steering),
            InputKind::FollowUp => Ok(Self::FollowUp),
        }
    }
}

/// An admission or a targeted withdrawal. Neither operation starts work.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Change {
    Submit {
        lane: Lane,
        text: String,
        configuration: String,
    },
    Withdraw {
        target: String,
    },
}

/// Frozen intent. The host authenticates the operator on every call.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub id: String,
    pub operator: String,
    pub change: Change,
}

/// A durable queue fact. Positions and session revisions use separate sequences.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub position: u64,
    pub leaf: u64,
    pub turn: Option<u64>,
    pub request: Request,
    anchor: [u8; 32],
}

/// Status of a submission in this snapshot, never proof of delivery.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Queued,
    /// Position in the session. Not proof of model delivery.
    Committed(u64),
    /// The original turn ended. A new turn cannot inherit this request.
    Held,
    /// Position of the withdrawal. The original request remains inspectable.
    Withdrawn(u64),
}

/// Queue position only. An exact retry returns the original position.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Receipt {
    pub position: u64,
    pub fresh: bool,
}

/// Keep this in trusted host storage when continuity must be established.
#[derive(Clone, PartialEq, Eq)]
pub struct Checkpoint {
    pub identity: String,
    pub position: u64,
    pub digest: [u8; 32],
}
/// An immutable snapshot. Retain the original when retrying a frozen request.
#[derive(Clone)]
pub struct View {
    commits: Vec<(u64, usize)>,
    writer: Arc<()>,
    file: Arc<Envelope>,
    leaf: u64,
    turn: Option<u64>,
    anchor: [u8; 32],
}
// Never trust this cache until BOTH the session and the complete queue
// file have been rechecked. The outstanding snapshots retain no file lock.
pub(in crate::harness) struct Cache {
    view: View,
    bytes: Vec<u8>,
}

impl Cache {
    // Keep the exact bytes and a new writer identity even before the first read.
    pub(in crate::harness) fn checked(
        bytes: Vec<u8>,
        snapshot: &crate::harness::SessionSnapshot,
        expected: &Checkpoint,
    ) -> Result<Self, Error> {
        let view = at_snapshot(&bytes, snapshot)?;
        if view.checkpoint() != *expected {
            return Err(Error::Stale);
        }
        Ok(Self { view, bytes })
    }
}

fn withdrawal<'a>(records: &'a [Record], id: &str) -> Option<&'a Record> {
    records
        .iter()
        .find(|r| matches!(&r.request.change, Change::Withdraw { target } if target == id))
}

impl Record {
    fn repeated_receipt(&self, base: &View, request: &Request) -> Result<Receipt, Error> {
        if self.request != *request || self.leaf != base.leaf || self.anchor != base.anchor {
            return Err(Error::Conflict);
        }
        Ok(Receipt {
            position: self.position,
            fresh: false,
        })
    }
}

impl View {
    fn same_snapshot(&self, base: &Self) -> bool {
        Arc::ptr_eq(&self.writer, &base.writer)
            && self.anchor == base.anchor
            && self.file.digest == base.file.digest
    }

    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            identity: self.identity().into(),
            position: self.records().len() as u64,
            digest: self.file.digest,
        }
    }
    /// Check a known prefix. A longer, valid history may already exist.
    pub fn verify_prefix(&self, mark: &Checkpoint) -> Result<(), Error> {
        let count = usize::try_from(mark.position).map_err(|_| Error::Stale)?;
        if mark.identity != self.identity() || self.file.prefix(count)? != mark.digest {
            return Err(Error::Stale);
        }
        Ok(())
    }
    pub fn identity(&self) -> &str {
        self.file.identity()
    }
    /// Last session sequence in this view.
    pub fn leaf(&self) -> u64 {
        self.leaf
    }
    /// Sequence of the active Begin, if any.
    pub fn turn(&self) -> Option<u64> {
        self.turn
    }
    pub fn records(&self) -> &[Record] {
        self.file.records()
    }
    pub fn find(&self, id: &str) -> Option<&Record> {
        self.records().iter().find(|r| r.request.id == id)
    }
    /// Only submissions have a status. Absence is not evidence of non-execution.
    pub fn status(&self, id: &str) -> Option<Status> {
        let record = self.find(id)?;
        if !matches!(record.request.change, Change::Submit { .. }) {
            return None;
        }
        if let Some(seq) = self.sequence(id) {
            return Some(Status::Committed(seq));
        }
        if let Some(w) = withdrawal(self.records(), id) {
            Some(Status::Withdrawn(w.position))
        } else if self.turn == record.turn {
            Some(Status::Queued)
        } else {
            Some(Status::Held)
        }
    }
}

impl Session {
    /// Opt in only while the session is empty. Never initialize during resume.
    /// Creation shares the source lock with SessionDirectory::create.
    /// Capacity or Busy at admission leaves the session writer usable.
    pub fn create_inputs(&mut self) -> Result<View, Error> {
        self.verify_owner()?;
        if !self.log.is_empty() {
            return Err(Error::State);
        }
        let disk = self.disk.as_ref().ok_or(Error::State)?;
        if disk.read_inputs()?.is_some() {
            return Err(Error::Conflict);
        }
        if self.inputs.is_some() {
            return Err(Error::Stale);
        }
        // Only a failed writer check under the directory lock invalidates
        // this session. Contention and name exhaustion remain retryable.
        let _reservation = disk.reserve_input_name(&mut self.poisoned)?;
        let view = View::empty(self.binding.clone())?;
        self.publish_inputs(view)
    }

    fn publish_inputs(&mut self, mut view: View) -> Result<View, Error> {
        let bytes = Arc::make_mut(&mut view.file).encode()?;
        let before = self.inputs.as_ref().map(|c| c.bytes.as_slice());
        let disk = self.disk.as_ref().ok_or(Error::State)?;
        if let Err(e) = disk.replace_inputs(before, &bytes) {
            // Publication may already have succeeded. Fence the entire writer.
            self.poisoned = true;
            return Err(e);
        }
        self.inputs = Some(Cache {
            view: view.clone(),
            bytes,
        });
        Ok(view)
    }

    /// Reload under the session lock. On takeover, compare the returned
    /// snapshot with the last trusted checkpoint before allowing any change.
    /// After exact takeover this also checks the first reload against
    /// the bytes retained at handoff. A missing or changed queue must
    /// be investigated before retrying with the verified original.
    pub fn inputs(&mut self) -> Result<View, Error> {
        self.verify_owner()?;
        let bytes = self
            .disk
            .as_ref()
            .ok_or(Error::State)?
            .read_inputs()?
            .ok_or(Error::Stale)?;
        let mut view = self.input_snapshot(&bytes)?;
        view.advance(&self.log)?;
        self.verify_owner()?;
        self.inputs = Some(Cache {
            view: view.clone(),
            bytes,
        });
        Ok(view)
    }

    fn input_snapshot(&self, bytes: &[u8]) -> Result<View, Error> {
        let Some(cache) = &self.inputs else {
            return View::decode(bytes, &self.binding);
        };
        if cache.bytes != bytes {
            return Err(Error::Stale);
        }
        Ok(cache.view.clone())
    }

    /// A receipt only confirms an entry in the input journal.
    pub fn change_inputs(&mut self, base: &View, req: Request) -> Result<Receipt, Error> {
        let mut now = self.inputs()?;
        if now.identity() != base.identity() {
            return Err(Error::Stale);
        }
        if let Some(old) = now.find(&req.id) {
            return old.repeated_receipt(base, &req);
        }
        if !now.same_snapshot(base) {
            return Err(Error::Stale);
        }
        let position = now.records().len() as u64 + 1;
        let record = Record {
            position,
            leaf: now.leaf,
            turn: now.turn,
            anchor: now.anchor,
            request: req,
        };
        now.validate(now.records(), &record)?;
        Arc::make_mut(&mut now.file).push(record);
        self.publish_inputs(now)?;
        Ok(Receipt {
            position,
            fresh: true,
        })
    }
}

#[cfg(test)]
mod tests;

pub(in crate::harness) fn at_snapshot(
    bytes: &[u8],
    snapshot: &crate::harness::SessionSnapshot,
) -> Result<View, Error> {
    let mut view = View::decode(bytes, snapshot.binding())?;
    view.advance(snapshot.since(0)?)?;
    Ok(view)
}

/// Validate the exact on-disk journal against the selected log without
/// recovering the writer or changing the disposition of any submission.
pub(in crate::harness) fn verify_withdrawals(
    bytes: &[u8],
    snapshot: &crate::harness::SessionSnapshot,
    expected: &Checkpoint,
) -> Result<(), Error> {
    let view = at_snapshot(bytes, snapshot)?;
    if view.checkpoint() != *expected {
        return Err(Error::Stale);
    }
    if view.records().iter().any(|r| {
        matches!(r.request.change, Change::Submit { .. })
            && !matches!(view.status(&r.request.id), Some(Status::Withdrawn(_)))
    }) {
        return Err(Error::State);
    }
    Ok(())
}
