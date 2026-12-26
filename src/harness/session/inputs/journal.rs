//! Private v1 journal. Replay both sequences together. Session entries can
//! advance without queue writes and multiple requests can share one leaf.
use super::super::{Action, Entry};
use super::{Binding, Change, Error, Record, View};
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
fn valid_id(s: &str) -> bool {
    (1..=96).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}
pub(super) fn validate(previous: &[Record], r: &Record) -> Result<(), Error> {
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
        } => {
            if text.len() > 4096 || text.trim().is_empty() || !valid_id(configuration) {
                return Err(Error::Invalid);
            }
            if r.turn.is_none() {
                return Err(Error::State);
            }
            if previous
                .iter()
                .filter(|p| matches!(p.request.change, Change::Submit { .. }))
                .count()
                >= SUBMISSIONS
            {
                return Err(Error::Capacity);
            }
        }
        Change::Withdraw { target } => {
            if !valid_id(target) {
                return Err(Error::Invalid);
            }
            if !previous.iter().any(|p| {
                p.request.id == *target && matches!(p.request.change, Change::Submit { .. })
            }) || previous.iter().any(
                |p| matches!(&p.request.change, Change::Withdraw { target: id } if id == target),
            ) {
                return Err(Error::State);
            }
        }
    }
    Ok(())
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
                identity: uuid::Uuid::new_v4().to_string(),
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
    pub(super) fn advance(&mut self, log: &[Entry]) -> Result<(), Error> {
        let records = self.file.records();
        // The writer only appends. For a checked cached prefix, extend the
        // anchor over the new session tail without revisiting past requests.
        let mut index = if self.leaf == 0 { 0 } else { records.len() };
        let tail = log.get(self.leaf as usize..).ok_or(Error::Stale)?;
        for entry in tail {
            self.anchor = digest(&(self.anchor, entry))?;
            match entry.action {
                Action::Begin { .. } => self.turn = Some(entry.sequence),
                Action::Finish { .. } | Action::Interrupt => self.turn = None,
                _ => (),
            }
            while let Some(r) = records.get(index)
                && r.leaf == entry.sequence
            {
                if r.position != index as u64 + 1
                    || r.anchor != self.anchor
                    || r.turn != self.turn
                    || validate(&records[..index], r).is_err()
                {
                    return Err(Error::Corrupt);
                }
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
