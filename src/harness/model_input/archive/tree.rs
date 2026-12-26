//! A path-local, append-only index. Locations point into owned batches.
//! An internal node is a sequence of earlier node numbers in this path.
use super::{Error, Id, wire::Batch};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

const LEAF: usize = 16 * 1024;
const LONG: usize = 8192;
const FANOUT: usize = 32;
const DEPTH: u8 = 3;
pub(super) const MAX_RECORDS: usize = 24576;
const MAX_VISITS: usize = 12288;

#[derive(Clone, Copy)]
pub(super) struct Root {
    pub index: u32,
    pub size: u32,
    pub digest: Id,
}

#[derive(Clone, Copy)]
pub(super) struct Span {
    batch: u32,
    start: u32,
    len: u16,
    level: u8,
}

impl Span {
    fn slice(self, bytes: &[u8]) -> Result<&[u8], Error> {
        let start = self.start as usize;
        bytes
            .get(start..start + self.len as usize)
            .ok_or(Error::Corrupt)
    }
}

#[derive(Default)]
pub(super) struct Index {
    pub spans: Vec<Span>,
    lookup: HashMap<Id, u32>,
}

impl Index {
    pub fn publish(&mut self, added: Index) {
        self.spans.extend(added.spans);
        self.lookup.extend(added.lookup);
    }

    pub fn view<'a>(&'a self, batches: &'a [Batch], spans: &'a [Span], raw: &'a [u8]) -> View<'a> {
        View {
            index: self,
            batches,
            spans,
            raw,
        }
    }

    fn find(&self, added: &[Span], id: u32) -> Result<Span, Error> {
        let i = id as usize;
        let span = if i < self.spans.len() {
            self.spans.get(i)
        } else {
            added.get(i - self.spans.len())
        };
        span.copied().ok_or(Error::Corrupt)
    }

    // A child must have been seen already and lie exactly one level below.
    pub fn validate(
        &self,
        added: &[Span],
        batch: u32,
        offset: usize,
        level: u8,
        data: &[u8],
    ) -> Result<Span, Error> {
        if data.is_empty() || level > DEPTH || data.len() > LEAF {
            return Err(Error::Corrupt);
        }
        if level != 0 {
            if data.len() > 4 * FANOUT || !data.len().is_multiple_of(4) {
                return Err(Error::Corrupt);
            }
            for child in data.as_chunks::<4>().0 {
                let entry = self.find(added, u32::from_le_bytes(*child))?;
                if entry.level + 1 != level {
                    return Err(Error::Corrupt);
                }
            }
        }
        Ok(Span {
            batch,
            start: offset as u32,
            len: data.len() as u16,
            level,
        })
    }
}

pub(super) struct View<'a> {
    index: &'a Index,
    batches: &'a [Batch],
    spans: &'a [Span],
    raw: &'a [u8],
}

impl View<'_> {
    pub fn expand(&self, root: Root) -> Result<Vec<u8>, Error> {
        let size = root.size as usize;
        if !(1..=super::super::BYTES).contains(&size) {
            return Err(Error::Corrupt);
        }
        let mut bytes = Vec::with_capacity(size);
        let mut left = MAX_VISITS;
        self.visit(root.index, size, &mut left, &mut bytes)?;
        let digest: Id = Sha256::digest(&bytes).into();
        if bytes.len() != size || digest != root.digest {
            return Err(Error::Corrupt);
        }
        Ok(bytes)
    }

    fn visit(
        &self,
        id: u32,
        size: usize,
        left: &mut usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Error> {
        *left = left.checked_sub(1).ok_or(Error::Corrupt)?;
        let span = self.index.find(self.spans, id)?;
        let batch = span.batch as usize;
        let bytes = if batch == self.batches.len() {
            self.raw
        } else {
            &self.batches.get(batch).ok_or(Error::Corrupt)?.bytes
        };
        let slice = span.slice(bytes)?;
        if span.level == 0 {
            if slice.len() > size - out.len() {
                return Err(Error::Corrupt);
            }
            out.extend_from_slice(slice);
        } else {
            for child in slice.as_chunks::<4>().0 {
                self.visit(u32::from_le_bytes(*child), size, left, out)?;
            }
        }
        Ok(())
    }
}

pub(super) struct Builder<'a> {
    pub bytes: Vec<u8>,
    pub added: Index,
    pub prior: &'a Index,
    pub batch: u32,
}

impl Builder<'_> {
    fn intern(&mut self, level: u8, raw: &[u8]) -> Result<u32, Error> {
        let hash: Id = Sha256::new()
            .chain_update(b"ls-input/node/v1")
            .chain_update([level])
            .chain_update(raw)
            .finalize()
            .into();
        if let Some(&id) = self
            .prior
            .lookup
            .get(&hash)
            .or_else(|| self.added.lookup.get(&hash))
        {
            return Ok(id);
        }
        if self.added.spans.len() >= MAX_RECORDS {
            return Err(Error::Limit);
        }
        let start = self.bytes.len() + 3;
        let span = self
            .prior
            .validate(&self.added.spans, self.batch, start, level, raw)?;
        let id = (self.prior.spans.len() + self.added.spans.len()) as u32;
        self.added.spans.push(span);
        self.added.lookup.insert(hash, id);
        self.bytes.push(level);
        self.bytes.extend_from_slice(&span.len.to_le_bytes());
        self.bytes.extend_from_slice(raw);
        Ok(id)
    }

    fn leaves(&mut self, segment: &[u8], ids: &mut Vec<u32>) -> Result<(), Error> {
        for raw in segment.chunks(LEAF) {
            ids.push(self.intern(0, raw)?);
        }
        Ok(())
    }

    // Keep large JSON string payloads aligned independently of fields,
    // surrounding punctuation and the length of earlier messages.
    pub fn document(&mut self, bytes: &[u8]) -> Result<u32, Error> {
        let mut ids = Vec::new();
        let mut head = 0;
        let mut opening = None;
        let mut escaped = false;
        for (i, &byte) in bytes.iter().enumerate() {
            if escaped {
                escaped = false;
                continue;
            }
            match byte {
                b'\\' => escaped = true,
                b'"' => {
                    let Some(mut start) = opening.take() else {
                        opening = Some(i + 1);
                        continue;
                    };
                    if i - start >= LONG {
                        // Completions may use a data URI where logical input
                        // carries a bare Base64 string. Retain the URI verbatim.
                        if let Some(skip) = data_prefix(&bytes[start..i]) {
                            start += skip;
                        }
                        self.leaves(&bytes[head..start], &mut ids)?;
                        self.leaves(&bytes[start..i], &mut ids)?;
                        head = i;
                    }
                }
                _ => {}
            }
        }
        self.leaves(&bytes[head..], &mut ids)?;
        for level in 1..=DEPTH {
            if ids.len() <= 1 {
                break;
            }
            let mut next = Vec::with_capacity(ids.len().div_ceil(FANOUT));
            for group in ids.chunks(FANOUT) {
                let mut data = [0u8; 4 * FANOUT];
                for (slot, id) in data.as_chunks_mut::<4>().0.iter_mut().zip(group) {
                    slot.copy_from_slice(&id.to_le_bytes());
                }
                next.push(self.intern(level, &data[..4 * group.len()])?);
            }
            ids = next;
        }
        match ids.as_slice() {
            [root] => Ok(*root),
            _ => Err(Error::Limit),
        }
    }
}

fn data_prefix(value: &[u8]) -> Option<usize> {
    if !value.starts_with(b"data:") {
        return None;
    }
    let delimiter = value.iter().take(256).position(|&b| b == b',')?;
    value[..delimiter]
        .ends_with(b";base64")
        .then_some(delimiter + 1)
}
