//! Version 2 keeps payloads in the data file. A fixed control frame binds
//! their kind, length, preparation seal and ordered full revision.
use super::{Checkpoint, Error, Pair, R, Revision, index};
use crate::harness::model_input::{archive, journal::terminal};
use sha2::{Digest, Sha256};

pub(super) const WIDTH: usize = index::TRACKED_WIDTH;
const META: usize = WIDTH - 32;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Input = 1,
    Terminal = 2,
}

impl Revision {
    pub(super) fn origin(header: &[u8], prepared: Checkpoint) -> Self {
        Self {
            number: 0,
            seal: Sha256::digest(header).into(),
            prepared,
        }
    }

    fn next(self, prepared: Checkpoint, meta: &[u8], payload: &[u8]) -> Self {
        let number = self.number + 1;
        let seal = Sha256::new()
            .chain_update(b"ls-input/revision/2")
            .chain_update(self.seal)
            .chain_update(number.to_le_bytes())
            .chain_update(meta)
            .chain_update(payload)
            .finalize()
            .into();
        Self {
            number,
            seal,
            prepared,
        }
    }
}

pub(super) fn commit(
    files: &mut Pair,
    prev: Revision,
    kind: Kind,
    at: Checkpoint,
    bytes: &[u8],
) -> R<Revision> {
    let mut control = [0u8; WIDTH];
    let len = u32::try_from(bytes.len()).map_err(|_| Error::Corrupt)?;
    control[0] = kind as u8;
    control[1..5].copy_from_slice(&len.to_le_bytes());
    control[5..META].copy_from_slice(&at.seal);
    let next = prev.next(at, &control[..META], bytes);
    control[META..].copy_from_slice(&next.seal);
    files.commit(bytes, &control)?;
    Ok(next)
}

pub(super) struct Frame<'a> {
    kind: Kind,
    len: usize,
    control: &'a [u8; WIDTH],
}

impl<'a> Frame<'a> {
    pub(super) fn parse(control: &'a [u8; WIDTH]) -> R<Self> {
        let kind = match control[0] {
            1 => Kind::Input,
            2 => Kind::Terminal,
            _ => return Err(Error::Corrupt),
        };
        let len =
            u32::from_le_bytes(control[1..5].try_into().map_err(|_| Error::Corrupt)?) as usize;
        if len == 0 {
            return Err(Error::Corrupt);
        }
        Ok(Self { kind, len, control })
    }

    pub(super) fn consume<'b>(
        &self,
        prev: Revision,
        bytes: &mut &'b [u8],
    ) -> R<(Kind, Revision, &'b [u8])> {
        let (payload, rest) = bytes.split_at_checked(self.len).ok_or(Error::Corrupt)?;
        let mut at = prev.prepared;
        if self.kind == Kind::Input {
            at.count += 1;
        }
        at.seal.copy_from_slice(&self.control[5..META]);
        let rev = prev.next(at, &self.control[..META], payload);
        if rev.seal != self.control[META..] {
            return Err(Error::Corrupt);
        }
        *bytes = rest;
        Ok((self.kind, rev, payload))
    }
}

// Validate both independent budgets before allocating the payload buffer.
#[derive(Default)]
pub(super) struct Budget {
    inputs: usize,
    prepared: usize,
    terminals: usize,
    size: usize,
}
impl Budget {
    pub(super) fn accept(&mut self, frame: &Frame<'_>) -> R<()> {
        match frame.kind {
            Kind::Input => {
                self.inputs += 1;
                self.prepared = self.prepared.checked_add(frame.len).ok_or(Error::Corrupt)?;
                if self.inputs > archive::MAX_BATCHES || self.prepared > archive::MAX_ENCODED {
                    return Err(Error::Corrupt);
                }
            }
            Kind::Terminal => {
                self.terminals += 1;
                if self.terminals > self.inputs || frame.len > terminal::LIMIT {
                    return Err(Error::Corrupt);
                }
            }
        }
        self.size = self.size.checked_add(frame.len).ok_or(Error::Corrupt)?;
        Ok(())
    }
    pub(super) fn size(&self) -> usize {
        self.size
    }
}
