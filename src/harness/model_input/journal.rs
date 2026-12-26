//! Local durable preparation history for one trusted source (Linux).
//!
//! Call on a blocking worker. The trusted host provides two distinct private
//! directories, protects the control root independently and keeps the original
//! association, intent and trusted checkpoint elsewhere. Exclude other writers,
//! concurrent changes, active forks and untrusted peers with this uid. Require
//! local storage with reliable locks and sync. Quarantine media or writeback
//! failures even if later inspection succeeds. Never infer permission to send.
mod files;
mod index;
use super::{
    Projection,
    archive::{self, Archive, Checkpoint, Snapshot},
};
use files::{Access, Pair};
use std::{fmt, fs::File};
type R<T> = Result<T, Error>;
type Id = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Invalid,
    Denied,
    Busy,
    Occupied,
    Missing,
    Diverged,
    Corrupt,
    Archive(archive::Error),
    Io,
    /// Stop and reconcile. Do not retry with a new source or new roots.
    Unconfirmed,
    Fenced,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Archive(e) => Some(e),
            _ => None,
        }
    }
}
impl From<std::io::Error> for Error {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}

/// An exclusive writer. Release by dropping after all operations have settled.
pub struct Journal {
    files: Pair,
    history: Archive,
    last: Checkpoint,
    fenced: bool,
}
impl fmt::Debug for Journal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Journal(..)")
    }
}
fn reopen(
    source: Id,
    at: Checkpoint,
    data: &File,
    control: &File,
    access: Access,
) -> R<(Pair, Archive)> {
    if source == [0; 32] {
        return Err(Error::Invalid);
    }
    let files = Pair::open(data, control, access)?;
    let history = index::load(source, &files)?;
    if history.position(at.count) != Some(at) {
        return Err(Error::Diverged);
    }
    Ok((files, history))
}
impl Journal {
    /// Initialize an empty history. Never replace existing entries.
    pub fn create(source: Id, data: &File, control: &File) -> R<Self> {
        if source == [0; 32] {
            return Err(Error::Invalid);
        }
        let history = Archive::new(source).map_err(Error::Archive)?;
        let mut files = Pair::open(data, control, Access::Create)?;
        index::initialize(source, &mut files).map_err(|_| Error::Unconfirmed)?;
        Ok(Self {
            files,
            last: history.checkpoint(),
            history,
            fenced: false,
        })
    }
    /// Reestablish durability for the independently authorized exact tip.
    /// Never pass an observed tip without resolving all outstanding intents.
    pub fn resume(source: Id, expected: Checkpoint, data: &File, control: &File) -> R<Self> {
        let (mut files, history) = reopen(source, expected, data, control, Access::Resume)?;
        if expected != history.checkpoint() {
            return Err(Error::Diverged);
        }
        files.establish(None).map_err(|_| Error::Unconfirmed)?;
        Ok(Self {
            files,
            history,
            last: expected,
            fenced: false,
        })
    }
    /// Last successful position known to this writer, even after fencing.
    pub fn confirmed(&self) -> Checkpoint {
        self.last
    }
    pub fn fenced(&self) -> bool {
        self.fenced
    }
    /// Record one distinct attempt. Success does not imply delivery.
    pub fn append(&mut self, site: Id, input: &Projection) -> R<Checkpoint> {
        if self.fenced {
            return Err(Error::Fenced);
        }
        self.fenced = true;
        self.files.check().map_err(|_| Error::Unconfirmed)?;
        let at = match self.history.append(site, input) {
            Ok(at) => at,
            Err(error) => {
                self.fenced = false;
                return Err(Error::Archive(error));
            }
        };
        let batch = self.history.batch(at).map_err(|_| Error::Unconfirmed)?;
        let record = index::record(at, batch.len()).map_err(|_| Error::Unconfirmed)?;
        self.files
            .commit(batch, &record)
            .map_err(|_| Error::Unconfirmed)?;
        self.last = at;
        self.fenced = false;
        Ok(at)
    }
}

/// Snapshot of the entire visible chain after verifying the trusted floor.
/// Does not flush, recover authority, advance the floor or confirm past sync.
pub fn inspect(source: Id, floor: Checkpoint, data: &File, control: &File) -> R<Readback> {
    let (_locks, history) = reopen(source, floor, data, control, Access::Inspect)?;
    Ok(Readback(history))
}
/// Sensitive private copy. The directory locks have been released.
pub struct Readback(Archive);
impl fmt::Debug for Readback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Readback(..)")
    }
}
impl Readback {
    /// Visible tip only. Not proof of a successful commit or a resume grant.
    pub fn observed(&self) -> Checkpoint {
        self.0.checkpoint()
    }
    pub fn position(&self, count: u32) -> Option<Checkpoint> {
        self.0.position(count)
    }
    pub fn read(&self, at: Checkpoint) -> R<Snapshot> {
        self.0.read(at).map_err(Error::Archive)
    }
}

#[cfg(test)]
mod tests;
