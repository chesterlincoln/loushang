//! Private v1 journal. Replay both sequences together. Session entries can
//! advance without queue writes and multiple requests can share one leaf.
use super::super::{Action, Entry};
use super::{Binding, Change, Error, Record, View};
use crate::harness::valid_id;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;
const SUBMISSIONS: usize = 64;
const FORMAT: u32 = 1;
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    identity: String,
    binding: Binding,
    records: Vec<Record>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    format: u32,
    pub(super) digest: [u8; 32],
    book: Book,
}
impl Book {
    fn prefix(&self, count: usize) -> Result<[u8; 32], Error> {
        let records = self.records.get(..count).ok_or(Error::Stale)?;
        digest(&(&self.identity, &self.binding, records))
    }
}
fn check_submission(
    previous: &[Record],
    turn: Option<u64>,
    text: &str,
    configuration: &str,
) -> Result<(), Error> {
    if text.len() > 4096 || text.trim().is_empty() || !valid_id(configuration) {
        return Err(Error::Invalid);
    }
    if turn.is_none() {
        return Err(Error::State);
    }
    let submissions = previous
        .iter()
        .filter(|p| matches!(p.request.change, Change::Submit { .. }));
    if submissions.count() >= SUBMISSIONS {
        return Err(Error::Capacity);
    }
    Ok(())
}

impl View {
    pub(super) fn validate(&self, previous: &[Record], r: &Record) -> Result<(), Error> {
        let req = &r.request;
        if !valid_id(&req.id) || !valid_id(&req.operator) {
            return Err(Error::Invalid);
        }
        if previous.iter().any(|e| e.request.id == req.id) {
            return Err(Error::Conflict);
        }
        match &req.change {
            Change::Submit {
                text,
                configuration,
                ..
            } => check_submission(previous, r.turn, text, configuration),
            Change::Withdraw { target } => self.check_withdrawal(previous, target),
        }
    }

    fn check_withdrawal(&self, previous: &[Record], target: &str) -> Result<(), Error> {
        if !valid_id(target) {
            return Err(Error::Invalid);
        }
        let submitted = previous
            .iter()
            .any(|p| p.request.id == target && matches!(p.request.change, Change::Submit { .. }));
        if !submitted
            || super::withdrawal(previous, target).is_some()
            || self.sequence(target).is_some()
        {
            return Err(Error::State);
        }
        Ok(())
    }
}
fn digest<T: Serialize>(data: &T) -> Result<[u8; 32], Error> {
    Ok(Sha256::digest(serde_json::to_vec(data).map_err(|_| Error::Io)?).into())
}

impl Envelope {
    pub(super) fn encode(&mut self) -> Result<Vec<u8>, Error> {
        self.digest = self.book.prefix(self.book.records.len())?;
        serde_json::to_vec(self).map_err(|_| Error::Io)
    }
    pub(super) fn identity(&self) -> &str {
        &self.book.identity
    }
    pub(super) fn records(&self) -> &[Record] {
        &self.book.records
    }
    pub(super) fn push(&mut self, r: Record) {
        self.book.records.push(r);
    }
    pub(super) fn prefix(&self, count: usize) -> Result<[u8; 32], Error> {
        if count == self.book.records.len() {
            return Ok(self.digest);
        }
        self.book.prefix(count)
    }
}
impl View {
    fn start(file: Envelope) -> Result<Self, Error> {
        Ok(Self {
            writer: Arc::new(()),
            commits: vec![],
            leaf: 0,
            turn: None,
            anchor: digest(&file.book.binding)?,
            file: Arc::new(file),
        })
    }
    pub(super) fn empty(binding: Binding) -> Result<Self, Error> {
        Self::start(Envelope {
            format: FORMAT,
            digest: [0; 32],
            book: Book {
                binding,
                identity: crate::harness::identity::allocate()?.to_string(),
                records: vec![],
            },
        })
    }
    pub(super) fn decode(bytes: &[u8], binding: &Binding) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Header {
            format: u32,
        }
        let header: Header = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
        if header.format != FORMAT {
            return Err(Error::Version);
        }
        let mut file: Envelope = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
        if file.book.binding != *binding {
            return Err(Error::Binding);
        }
        if file.records().len() > 2 * SUBMISSIONS
            || uuid::Uuid::parse_str(file.identity()).is_err()
            || file.encode()? != bytes
        {
            return Err(Error::Corrupt);
        }
        Self::start(file)
    }
    fn apply_entry(&mut self, entry: &Entry, index: usize) -> Result<(), Error> {
        self.anchor = digest(&(self.anchor, entry))?;
        match entry.action {
            Action::Input(ref commit) => self.replay_commit(entry.sequence, index, commit)?,
            Action::Begin { .. } => self.turn = Some(entry.sequence),
            Action::Finish { .. } | Action::Interrupt => self.turn = None,
            _ => (),
        }
        Ok(())
    }

    fn replay_record(&self, previous: &[Record], r: &Record) -> Result<(), Error> {
        if r.position != previous.len() as u64 + 1 || r.anchor != self.anchor || r.turn != self.turn
        {
            return Err(Error::Corrupt);
        }
        self.validate(previous, r).map_err(|_| Error::Corrupt)
    }

    pub(super) fn advance(&mut self, log: &[Entry]) -> Result<(), Error> {
        let file = self.file.clone();
        let records = file.records();
        // The writer only appends. For a checked cached prefix, extend the
        // anchor over the new session tail without revisiting past requests.
        let mut index = if self.leaf == 0 { 0 } else { records.len() };
        let tail = log.get(self.leaf as usize..).ok_or(Error::Stale)?;
        for entry in tail {
            self.apply_entry(entry, index)?;
            while let Some(r) = records.get(index)
                && r.leaf == entry.sequence
            {
                self.replay_record(&records[..index], r)?;
                index += 1;
            }
        }
        if index != records.len() {
            return Err(Error::Corrupt);
        }
        self.leaf = log.len() as u64;
        Ok(())
    }
}
