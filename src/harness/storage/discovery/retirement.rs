//! Retirement keeps the marker, replacing only the selected idle history.
//! Callers must independently establish authority and the original source.
use super::super::{HeldLock, Storage, inputs::read_queue};
use super::{resume::same_file, *};
use crate::harness::inputs::{Checkpoint, verify_withdrawals};
use rustix::fs::{AtFlags, unlinkat};
use serde::{Deserialize, Serialize};
use std::{io::Write, os::fd::AsRawFd};

pub mod retention;
#[cfg(test)]
mod tests;

/// A local observation. Compare all public request fields to trusted host
/// records. A fresh observation alone cannot prove durability or grant consent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Retirement {
    pub session: String,
    pub revision: u64,
    pub operation: String,
    pub selection: [u8; 32],
    /// If true, the journal may still contain text. Confirm cleanup separately.
    pub remaining_inputs: bool,
    source: (u64, u64),
    transaction: [u8; 16],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    session: String,
    revision: u64,
    operation: String,
    selection: [u8; 32],
    transaction: [u8; 16],
    queue: Option<[u8; 32]>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Tombstone {
    format: u32,
    record: Record,
    digest: [u8; 32],
}

impl Record {
    fn digest(&self) -> Result<[u8; 32], Error> {
        Ok(Sha256::digest(serde_json::to_vec(self).map_err(|_| Error::Io)?).into())
    }
    fn observation(&self, root: &File) -> Result<Retirement, Error> {
        let m = root.metadata().map_err(|_| Error::Io)?;
        Ok(Retirement {
            session: self.session.clone(),
            operation: self.operation.clone(),
            selection: self.selection,
            revision: self.revision,
            remaining_inputs: self.queue.is_some(),
            transaction: self.transaction,
            source: (m.dev(), m.ino()),
        })
    }
}

impl SessionSummary {
    /// Store with the authorized source, binding, revision and operation ID.
    /// This binds the exact selected history and queue checkpoint, not the source.
    pub fn retirement_key(&self, checkpoint: Option<&Checkpoint>) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.fingerprint);
        if let Some(c) = checkpoint {
            h.update(c.identity.as_bytes());
            h.update(c.position.to_be_bytes());
            h.update(c.digest);
        }
        h.finalize().into()
    }
}

pub(super) fn retired(id: &str, bytes: &[u8]) -> Result<bool, Error> {
    if bytes.len() > 2048 {
        return Ok(false);
    }
    if Tombstone::is_marker(bytes)? {
        Tombstone::validated_record(id, bytes)?;
        return Ok(true);
    }
    Ok(false)
}

impl Tombstone {
    const FORMAT: u32 = 5;

    fn is_marker(bytes: &[u8]) -> Result<bool, Error> {
        #[derive(Deserialize)]
        struct Header {
            format: u32,
        }
        let header: Header = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
        Ok(header.format == Self::FORMAT)
    }

    fn decode(id: &str, bytes: &[u8]) -> Result<Option<Record>, Error> {
        if !Self::is_marker(bytes)? {
            if parse_log(bytes, None)?.binding.session != id {
                return Err(Error::Binding);
            }
            return Ok(None);
        }
        Self::validated_record(id, bytes).map(Some)
    }

    fn validated_record(id: &str, bytes: &[u8]) -> Result<Record, Error> {
        if bytes.len() > 2048 {
            return Err(Error::Corrupt);
        }
        let saved: Self = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
        let record = saved.record;
        if record.session != id
            || !valid_id(&record.operation)
            || saved.digest != record.digest()?
        {
            return Err(Error::Corrupt);
        }
        Ok(record)
    }

    fn stage(base: &Path, record: Record) -> Result<tempfile::NamedTempFile, Error> {
        let saved = Self {
            format: Self::FORMAT,
            digest: record.digest()?,
            record,
        };
        let bytes = serde_json::to_vec(&saved).map_err(|_| Error::Io)?;
        let mut tmp = tempfile::NamedTempFile::new_in(base).map_err(|_| Error::Io)?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| Error::Io)?;
        Ok(tmp)
    }
}

impl SessionDirectory {
    fn record(&self, id: &str) -> Result<Option<Record>, Error> {
        if !valid_id(id) {
            return Err(Error::Invalid);
        }
        self.verify()?;
        let Some(file) = visible(&self.root, id)? else {
            return Ok(None);
        };
        let record = Tombstone::decode(id, &read_log(&file)?)?;
        if record.is_some() {
            self.marked(id)?;
        }
        self.verify()?;
        Ok(record)
    }

    /// Read the current receipt without acquiring a writer. Absence is not
    /// proof that an earlier request never took effect.
    pub fn retirement(&self, id: &str) -> Result<Option<Retirement>, Error> {
        self.record(id)?
            .map(|r| r.observation(&self.root))
            .transpose()
    }

    /// Retire one idle selection. Only call after consent, checking other work
    /// references and persisting the intent. On uncertain I/O, query first.
    /// A racing submitter may see Busy, Stale or Version. Recheck the original
    /// request even after an error. A replay may only observe a visible receipt.
    /// After lost confirmation, call finish_retirement even if no inputs remain.
    pub fn retire(
        &self,
        item: &SessionSummary,
        op: &str,
        checkpoint: Option<&Checkpoint>,
    ) -> Result<Retirement, Error> {
        if !valid_id(op) {
            return Err(Error::Invalid);
        }
        if !Arc::ptr_eq(&self.identity, &item.identity) {
            return Err(Error::Stale);
        }
        let id = &item.binding.session;
        let selection = item.retirement_key(checkpoint);
        if let Some(saved) = self.retirement(id)? {
            if saved.operation != op
                || saved.selection != selection
                || saved.revision != item.revision
            {
                return Err(Error::Conflict);
            }
            return Ok(saved);
        }
        self.retire_selected(item, op, checkpoint, selection)
    }

    fn retire_selected(
        &self,
        item: &SessionSummary,
        op: &str,
        checkpoint: Option<&Checkpoint>,
        selection: [u8; 32],
    ) -> Result<Retirement, Error> {
        let (disk, view) = self.prepare_resume(item)?.acquire()?;
        let queue = retirement_queue(&disk, &view, checkpoint)?;
        let record = Record {
            session: item.binding.session.clone(),
            operation: op.to_owned(),
            revision: item.revision,
            selection,
            transaction: crate::harness::identity::allocate()?.into_bytes(),
            queue: queue.as_ref().map(|data| Sha256::digest(data).into()),
        };
        self.publish_receipt(record, || {
            self.verify()?;
            disk.verify()?;
            if disk.read_inputs()? != queue {
                return Err(Error::Stale);
            }
            Ok(())
        })
    }

    /// Confirm durability and remove only the originally validated journal.
    /// Safe to repeat with the original receipt after an uncertain result.
    pub fn finish_retirement(&self, receipt: &Retirement) -> Result<Retirement, Error> {
        let (guard, record) = Cleanup::acquire(self, receipt)?;
        guard.finish(record)
    }

    fn publish_receipt(
        &self,
        record: Record,
        check: impl FnOnce() -> Result<(), Error>,
    ) -> Result<Retirement, Error> {
        let proof = record.observation(&self.root)?;
        let base = PathBuf::from(format!("/proc/self/fd/{}", self.root.as_raw_fd()));
        let path = base.join(format!("{}.json", record.session));
        let tmp = Tombstone::stage(&base, record)?;
        check()?;
        #[cfg(test)]
        tests::fault(tests::Stage::Prepared)?;
        tmp.persist(path).map_err(|_| Error::Io)?;
        #[cfg(test)]
        tests::fault(tests::Stage::Published)?;
        self.confirm_publication(proof)
    }

    fn confirm_publication(&self, proof: Retirement) -> Result<Retirement, Error> {
        self.root.sync_all().map_err(|_| Error::Io)?;
        if self.retirement(&proof.session)?.as_ref() != Some(&proof) {
            return Err(Error::Io);
        }
        Ok(proof)
    }
}

fn retirement_queue(
    disk: &Storage,
    view: &SessionSnapshot,
    checkpoint: Option<&Checkpoint>,
) -> Result<Option<Vec<u8>>, Error> {
    // An absent journal does not mean a session never referenced one.
    if view.state() != &State::Idle || view.references_inputs() {
        return Err(Error::State);
    }
    let queue = disk.read_inputs()?;
    match (&queue, checkpoint) {
        (None, None) => (),
        (Some(bytes), Some(expected)) => verify_withdrawals(bytes, view, expected)?,
        _ => return Err(Error::Stale),
    }
    Ok(queue)
}

// Keep the original marker locked through the last receipt verification.
struct Cleanup<'a> {
    directory: &'a SessionDirectory,
    held: HeldLock,
    current: Retirement,
}

impl<'a> Cleanup<'a> {
    fn acquire(
        directory: &'a SessionDirectory,
        receipt: &Retirement,
    ) -> Result<(Self, Record), Error> {
        let id = &receipt.session;
        if !valid_id(id) {
            return Err(Error::Invalid);
        }
        directory.verify()?;
        let held = HeldLock::acquire(directory.marked(id)?)?;
        let record = directory.record(id)?.ok_or(Error::Stale)?;
        let current = record.observation(&directory.root)?;
        let mut expected = receipt.clone();
        expected.remaining_inputs = current.remaining_inputs;
        if expected != current {
            return Err(Error::Conflict);
        }
        Ok((
            Self {
                directory,
                held,
                current,
            },
            record,
        ))
    }

    fn verify(&self) -> Result<(), Error> {
        let id = &self.current.session;
        self.directory.verify()?;
        same_file(&self.directory.marked(id)?, &self.held.0)?;
        if self.directory.retirement(id)?.as_ref() != Some(&self.current) {
            return Err(Error::Stale);
        }
        Ok(())
    }

    fn finish(self, mut record: Record) -> Result<Retirement, Error> {
        // Make the observed tombstone durable before unlinking anything.
        self.verify()?;
        self.directory.root.sync_all().map_err(|_| Error::Io)?;
        let name = format!("{}.inputs", self.current.session);
        let data = read_queue(&self.directory.root, &name)?;
        let Some(digest) = record.queue.take() else {
            if data.is_some() {
                return Err(Error::Stale);
            }
            self.verify()?;
            return Ok(self.current);
        };
        self.remove_queue(&name, data, digest)?;
        self.directory
            .publish_receipt(record, || self.verify_absent(&name))
    }

    fn remove_queue(
        &self,
        name: &str,
        data: Option<Vec<u8>>,
        digest: [u8; 32],
    ) -> Result<(), Error> {
        if let Some(bytes) = data {
            if digest != <[u8; 32]>::from(Sha256::digest(bytes)) {
                return Err(Error::Stale);
            }
            self.verify()?;
            unlinkat(&self.directory.root, name, AtFlags::empty()).map_err(|_| Error::Io)?;
        }
        #[cfg(test)]
        tests::fault(tests::Stage::Unlinked)?;
        self.directory.root.sync_all().map_err(|_| Error::Io)
    }

    fn verify_absent(&self, name: &str) -> Result<(), Error> {
        self.verify()?;
        if read_queue(&self.directory.root, name)?.is_some() {
            return Err(Error::Stale);
        }
        Ok(())
    }
}
