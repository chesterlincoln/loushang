//! The on-disk format is private. UI messages must never be decoded as this type.
use super::{Action, Binding, Entry, Error};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};

const LIMIT: usize = 32 * 1024 * 1024;
const RESERVE: usize = 4 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log<'a> {
    format: u32,
    digest: String,
    binding: std::borrow::Cow<'a, Binding>,
    entries: std::borrow::Cow<'a, [Entry]>,
}
pub(super) struct Storage {
    dir: File,
    lock: File,
    path: PathBuf,
    #[cfg(test)]
    pub(super) fail_sync: bool,
}
fn safe(file: &File, dir: bool) -> Result<(), Error> {
    let m = file.metadata().map_err(|_| Error::Io)?;
    if m.uid() != rustix::process::getuid().as_raw()
        || m.mode() & 0o077 != 0
        || if dir {
            !m.is_dir()
        } else {
            !m.is_file() || m.nlink() != 1
        }
    {
        return Err(Error::Denied);
    }
    Ok(())
}
fn options() -> OpenOptions {
    use rustix::fs::OFlags;
    let mut o = OpenOptions::new();
    o.read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    o
}
impl Storage {
    pub(super) fn open(path: &Path, b: &Binding) -> Result<Self, Error> {
        if !(1..=96).contains(&b.session.len())
            || !b
                .session
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            || [&b.product, &b.model, &b.workspace]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 4096)
        {
            return Err(Error::Binding);
        }
        let dir = options().open(path).map_err(|_| Error::Denied)?;
        safe(&dir, true)?;
        let base = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        let lock = options()
            .write(true)
            .create(true)
            .mode(0o600)
            .open(base.join(format!("{}.lock", b.session)))
            .map_err(|_| Error::Io)?;
        safe(&lock, false)?;
        lock.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => Error::Busy,
            _ => Error::Io,
        })?;
        let path = base.join(format!("{}.json", b.session));
        Ok(Self {
            dir,
            lock,
            path,
            #[cfg(test)]
            fail_sync: false,
        })
    }
    pub(super) fn load(&self, b: &Binding) -> Result<Vec<Entry>, Error> {
        let file = match options().open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if self.lock.metadata().map_err(|_| Error::Io)?.len() != 0 {
                    return Err(Error::Corrupt);
                }
                self.save(b, &[], None)?;
                self.mark()?;
                return Ok(vec![]);
            }
            Err(_) => return Err(Error::Io),
        };
        safe(&file, false)?;
        let mut bytes = Vec::new();
        file.take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Io)?;
        if bytes.len() > LIMIT {
            return Err(Error::Capacity);
        }
        #[derive(Deserialize)]
        struct Header {
            format: u32,
        }
        let header: Header = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        if header.format != 1 {
            return Err(Error::Version);
        }
        let log: Log = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        if log.binding.as_ref() != b {
            return Err(Error::Binding);
        }
        if log.digest != checksum(b, log.entries.as_ref())? {
            return Err(Error::Corrupt);
        }
        self.mark()?;
        Ok(log.entries.into_owned())
    }
    fn mark(&self) -> Result<(), Error> {
        if self.lock.metadata().map_err(|_| Error::Io)?.len() == 0 {
            (&self.lock)
                .write_all(b"1")
                .and_then(|_| self.lock.sync_all())
                .map_err(|_| Error::Io)?;
        }
        Ok(())
    }
    pub(super) fn save(
        &self,
        b: &Binding,
        entries: &[Entry],
        action: Option<&Action>,
    ) -> Result<(), Error> {
        let bytes = serde_json::to_vec(&Log {
            format: 1,
            digest: checksum(b, entries)?,
            binding: std::borrow::Cow::Borrowed(b),
            entries: std::borrow::Cow::Borrowed(entries),
        })
        .map_err(|_| Error::Io)?;
        let budget = match action {
            Some(Action::Resolve { .. } | Action::Finish { .. }) => LIMIT,
            Some(Action::Interrupt) => LIMIT - 4096,
            Some(Action::Result { .. }) => LIMIT - 8192,
            _ => LIMIT - RESERVE,
        };
        if bytes.len() > budget {
            return Err(Error::Capacity);
        }
        let mut tmp = tempfile::NamedTempFile::new_in(self.path.parent().ok_or(Error::Io)?)
            .map_err(|_| Error::Io)?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| Error::Io)?;
        tmp.persist(&self.path).map_err(|_| Error::Io)?;
        #[cfg(test)]
        if self.fail_sync {
            return Err(Error::Io);
        }
        self.dir.sync_all().map_err(|_| Error::Io)
    }
}
fn checksum(b: &Binding, entries: &[Entry]) -> Result<String, Error> {
    let mut hash = Sha256::new();
    serde_json::to_writer(&mut hash, &(b, entries)).map_err(|_| Error::Io)?;
    Ok(format!("{:x}", hash.finalize()))
}
