//! Private incremental encoding for one linear history.
//!
//! The trusted owner supplies a unique source and stores the returned
//! checkpoints separately. This layer performs no I/O, grants no authority,
//! and makes no claims about transport, durability or freshness.
mod tree;
mod wire;

use super::Projection;
use std::{collections::HashSet, fmt};
use tree::{Index, Span};
use wire::{Batch, Header};

type Id = [u8; 32];
pub(super) const MAX_BATCHES: usize = 4096;
pub(super) const MAX_ENCODED: usize = 256 << 20;
const MAX_BATCH: usize = 68 << 20;
const MAX_DECODED: usize = 2 << 30;

#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// A zero source or sampling site.
    Identity,
    /// The attempt cannot follow this history.
    Sequence,
    /// No such nonempty prefix in this archive.
    Position,
    /// Unverifiable history, unsupported format or malformed data.
    Corrupt,
    /// This operation would exceed an archive budget.
    Limit,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

/// Identifies one complete prefix, including the version and source.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Checkpoint {
    pub count: u32,
    pub seal: Id,
}

/// A private, reconstructed attempt. This never grants permission to resend.
pub struct Snapshot {
    site: Id,
    input: Projection,
}
impl Snapshot {
    pub fn site(&self) -> Id {
        self.site
    }
    pub fn input(&self) -> &Projection {
        &self.input
    }
}

#[derive(Default)]
struct Budget {
    encoded: usize,
    decoded: usize,
}

impl Budget {
    fn extend(&self, bytes: usize, expanded: usize) -> Result<Self, Error> {
        if bytes > MAX_BATCH
            || bytes > MAX_ENCODED - self.encoded
            || expanded > MAX_DECODED - self.decoded
        {
            return Err(Error::Limit);
        }
        Ok(Self {
            encoded: self.encoded + bytes,
            decoded: self.decoded + expanded,
        })
    }
}

/// An in-memory writer and verifier for one source. Use one per branch.
pub struct Archive {
    first: Checkpoint,
    batches: Vec<Batch>,
    index: Index,
    sites: HashSet<Id>,
    calls: HashSet<String>,
    budget: Budget,
}

macro_rules! redacted {
    ($t:ty) => {
        impl fmt::Debug for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($t), "(..)"))
            }
        }
    };
}
redacted!(Archive);
redacted!(Snapshot);
redacted!(Checkpoint);

impl Archive {
    pub fn new(source: Id) -> Result<Self, Error> {
        if source == [0; 32] {
            return Err(Error::Identity);
        }
        Ok(Self {
            first: wire::origin(source),
            batches: Vec::new(),
            index: Index::default(),
            sites: HashSet::new(),
            calls: HashSet::new(),
            budget: Budget::default(),
        })
    }

    pub fn checkpoint(&self) -> Checkpoint {
        self.batches.last().map_or(self.first, |b| b.at)
    }

    /// Local lookup only. A returned checkpoint cannot authenticate itself.
    pub fn position(&self, count: u32) -> Option<Checkpoint> {
        match count {
            0 => Some(self.first),
            n => self.batches.get(n as usize - 1).map(|b| b.at),
        }
    }

    fn entry(&self, at: Checkpoint) -> Result<&Batch, Error> {
        at.count
            .checked_sub(1)
            .and_then(|n| self.batches.get(n as usize))
            .filter(|b| b.at == at)
            .ok_or(Error::Position)
    }

    /// Only this prefix's last batch. All earlier batches are needed for restore.
    pub fn batch(&self, at: Checkpoint) -> Result<&[u8], Error> {
        Ok(&self.entry(at)?.bytes)
    }

    // Inspect only authenticated identities. Looking up a terminal should
    // never expand a potentially large logical request or transport body.
    pub(super) fn identity(&self, at: Checkpoint) -> Result<(Id, &str, u16), Error> {
        let header = &self.entry(at)?.header;
        Ok((header.site, &header.call, header.attempt))
    }

    pub(super) fn has_site(&self, site: Id) -> bool {
        self.sites.contains(&site)
    }

    pub fn read(&self, at: Checkpoint) -> Result<Snapshot, Error> {
        let batch = self.entry(at)?;
        let input = self.expand(&batch.header, &[], &[])?;
        Ok(Snapshot {
            site: batch.header.site,
            input,
        })
    }

    fn expand(&self, header: &Header, pending: &[Span], bytes: &[u8]) -> Result<Projection, Error> {
        let view = self.index.view(&self.batches, pending, bytes);
        let [a, b] = header.roots;
        Ok(Projection {
            id: header.call.clone(),
            number: header.attempt,
            logical: view.expand(a)?,
            prepared: view.expand(b)?,
            logical_digest: a.digest,
            prepared_digest: b.digest,
        })
    }

    fn check_sequence(&self, site: Id, p: &Projection) -> Result<(), Error> {
        if site == [0; 32] {
            return Err(Error::Identity);
        }
        if p.attempt() == 1 {
            if self.sites.contains(&site) || self.calls.contains(p.call_id()) {
                return Err(Error::Sequence);
            }
            return Ok(());
        }
        self.check_retry(site, p)
    }

    fn check_retry(&self, site: Id, p: &Projection) -> Result<(), Error> {
        let last = &self.batches.last().ok_or(Error::Sequence)?.header;
        if last.site != site || last.call != p.call_id() || last.attempt + 1 != p.attempt() {
            return Err(Error::Sequence);
        }
        let logical = last.roots[0];
        if logical.digest != p.logical_digest()
            || self.index.view(&self.batches, &[], &[]).expand(logical)? != p.logical()
        {
            return Err(Error::Sequence);
        }
        Ok(())
    }

    /// Append one prepared attempt in memory. Discard the candidate writer
    /// and reconcile externally if subsequent persistence is uncertain.
    pub fn append(&mut self, site: Id, input: &Projection) -> Result<Checkpoint, Error> {
        self.check_sequence(site, input)?;
        if self.batches.len() >= MAX_BATCHES {
            return Err(Error::Limit);
        }
        let decoded = input.logical().len() + input.prepared().len();
        self.budget.extend(0, decoded)?;
        let (batch, additions) = wire::encode(self, site, input)?;
        let budget = self.budget.extend(batch.bytes.len(), decoded)?;
        let at = batch.at;
        self.verify_documents(input, &batch, &additions.spans)?;
        if input.attempt() == 1 {
            self.sites.insert(site);
            self.calls.insert(input.call_id().to_owned());
        }
        self.index.publish(additions);
        self.batches.push(batch);
        self.budget = budget;
        Ok(at)
    }

    fn verify_documents(
        &self,
        input: &Projection,
        batch: &Batch,
        spans: &[Span],
    ) -> Result<(), Error> {
        // Every fallible check precedes publication, including verification
        // that the new references recover the two exact input documents.
        let restored = self.expand(&batch.header, spans, &batch.bytes)?;
        if restored.logical() != input.logical() || restored.prepared() != input.prepared() {
            return Err(Error::Corrupt);
        }
        Ok(())
    }

    /// Restore exactly a known prefix, never an untrusted "latest" tip.
    /// Authenticate the ordered bytes before following any internal links.
    pub fn restore<'a>(
        source: Id,
        expected: Checkpoint,
        batches: impl IntoIterator<Item = &'a [u8]>,
    ) -> Result<Self, Error> {
        let mut archive = Self::new(source)?;
        let history = archive.authenticate(expected, batches)?;
        for raw in history {
            archive.restore_batch(raw)?;
        }
        Ok(archive)
    }

    fn restore_batch(&mut self, raw: &[u8]) -> Result<(), Error> {
        let (header, spans) = wire::parse(self, raw)?;
        let input = self.expand(&header, &spans, raw)?;
        // Rebuild canonical nodes. This also rejects orphans, redundant
        // representations and attempts that violate sequence rules.
        let at = self
            .append(header.site, &input)
            .map_err(|error| match error {
                Error::Limit => Error::Limit,
                _ => Error::Corrupt,
            })?;
        if self.batch(at)? != raw {
            return Err(Error::Corrupt);
        }
        Ok(())
    }

    fn authenticate<'a>(
        &self,
        expected: Checkpoint,
        batches: impl IntoIterator<Item = &'a [u8]>,
    ) -> Result<Vec<&'a [u8]>, Error> {
        if expected.count as usize > MAX_BATCHES {
            return Err(Error::Limit);
        }
        let mut history = Vec::with_capacity(expected.count as usize);
        let mut tip = self.first;
        let mut budget = Budget::default();
        for bytes in batches {
            if tip.count >= expected.count {
                return Err(Error::Corrupt);
            }
            budget = budget.extend(bytes.len(), 0)?;
            tip = wire::next(tip, bytes);
            history.push(bytes);
        }
        if tip != expected {
            return Err(Error::Corrupt);
        }
        Ok(history)
    }
}

#[cfg(test)]
mod tests;
