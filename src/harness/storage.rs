//! The on-disk format is private. UI messages must never be decoded as this type.
use super::{Action, Binding, Entry, Error};
use rustix::{
    fs::{AtFlags, CWD, FileType, Mode, OFlags, ResolveFlags, openat, openat2, statat},
    io::Errno,
};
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
mod branch;
pub use branch::{Ancestor, ForkPoint};
pub(super) struct History {
    pub(super) binding: Binding,
    pub(super) entries: Vec<Entry>,
    pub(super) ancestry: Vec<Ancestor>,
}
fn encode_log(b: &Binding, ancestry: &[Ancestor], entries: &[Entry]) -> Result<Vec<u8>, Error> {
    if !ancestry.is_empty() {
        return branch::encode(b, ancestry, entries);
    }
    let bytes = serde_json::to_vec(&Log {
        format: format(entries),
        digest: checksum(b, entries)?,
        binding: std::borrow::Cow::Borrowed(b),
        entries: std::borrow::Cow::Borrowed(entries),
    })
    .map_err(|_| Error::Io)?;
    Ok(bytes)
}
mod admission;
mod discovery;
mod inputs;
pub use discovery::{ResumeSelection, Retirement, SessionDirectory, SessionSummary};
mod identity;
pub(super) use identity::Origin;
use identity::Published;

pub(super) struct Storage {
    ancestry: Vec<Ancestor>,
    root: PathBuf,
    published: Option<Published>,
    dir: File,
    lock: HeldLock,
    path: PathBuf,
    #[cfg(test)]
    pub(super) fail_sync: bool,
    #[cfg(test)]
    pub(super) replace_after_publish: bool,
}
fn safe(file: &File, dir: bool) -> Result<(), Error> {
    let m = file.metadata().map_err(|_| Error::Io)?;
    // A reader may already hold the old inode of an atomic replacement.
    if !dir && m.is_file() && m.nlink() == 0 {
        return Err(Error::Busy);
    }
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
    let mut o = OpenOptions::new();
    o.read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    o
}
fn valid_id(id: &str) -> bool {
    (1..=96).contains(&id.len())
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
}
fn validate(b: &Binding) -> Result<(), Error> {
    if !valid_id(&b.session)
        || [&b.product, &b.model, &b.workspace]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 4096)
    {
        return Err(Error::Binding);
    }
    Ok(())
}

fn directory(path: &Path, b: &Binding) -> Result<(File, PathBuf), Error> {
    validate(b)?;
    let dir = options().open(path).map_err(|_| Error::Denied)?;
    safe(&dir, true)?;
    let base = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
    Ok((dir, base))
}

fn read_log(file: &File) -> Result<Vec<u8>, Error> {
    safe(file, false)?;
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Io)?;
    if bytes.len() > LIMIT {
        return Err(Error::Capacity);
    }
    Ok(bytes)
}

fn decode(file: File, b: &Binding) -> Result<History, Error> {
    parse(&read_log(&file)?, b)
}

// Choose the oldest representation that preserves all committed semantics.
fn format(entries: &[Entry]) -> u32 {
    let mut format = 1;
    for entry in entries {
        match entry.action {
            Action::Rename { .. } => return 3,
            Action::Note { .. } | Action::Settled { .. } => format = 2,
            _ => {}
        }
    }
    format
}
fn parse(bytes: &[u8], b: &Binding) -> Result<History, Error> {
    parse_log(bytes, Some(b))
}

fn parse_log(bytes: &[u8], expected: Option<&Binding>) -> Result<History, Error> {
    #[derive(Deserialize)]
    struct Header {
        format: u32,
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
    if header.format == 4 {
        return branch::decode(bytes, expected);
    }
    if !matches!(header.format, 1..=3) {
        return Err(Error::Version);
    }
    let log: Log = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
    if log.format != format(&log.entries)
        || (log.format >= 2
            && log
                .entries
                .iter()
                .any(|e| matches!(e.action, Action::Resolve { .. })))
    {
        return Err(Error::Version);
    }
    let b = log.binding.as_ref();
    validate(b)?;
    if expected.is_some_and(|expected| expected != b) {
        return Err(Error::Binding);
    }
    if log.digest != checksum(b, log.entries.as_ref())? {
        return Err(Error::Corrupt);
    }
    Ok(History {
        binding: log.binding.into_owned(),
        entries: log.entries.into_owned(),
        ancestry: vec![],
    })
}

fn read_error(e: Errno) -> Error {
    match e {
        Errno::ACCESS
        | Errno::PERM
        | Errno::LOOP
        | Errno::NOTDIR
        | Errno::NOENT
        | Errno::NAMETOOLONG
        | Errno::INVAL => Error::Denied,
        _ => Error::Io,
    }
}

fn read_root(path: &Path, b: &Binding) -> Result<File, Error> {
    validate(b)?;
    private_root(path)
}
fn private_root(path: &Path) -> Result<File, Error> {
    let dir = File::from(
        openat2(
            CWD,
            path,
            OFlags::CLOEXEC | OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )
        .map_err(read_error)?,
    );
    safe(&dir, true)?;
    Ok(dir)
}

// Use only a validated single name relative to the pinned directory.
// Thus ENOENT can only mean the child is absent, even without procfs.
fn existing(dir: &File, name: &str) -> Result<Option<File>, Error> {
    match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(m) if FileType::from_raw_mode(m.st_mode) != FileType::RegularFile => {
            return Err(Error::Denied);
        }
        Ok(_) => (),
        Err(Errno::NOENT) => return Ok(None),
        Err(e) => return Err(read_error(e)),
    }
    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NONBLOCK;
    match openat(dir, name, flags, Mode::empty()) {
        Ok(fd) => Ok(Some(File::from(fd))),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(read_error(e)),
    }
}

pub(super) fn inspect(path: &Path, b: &Binding) -> Result<Option<History>, Error> {
    let dir = read_root(path, b)?;
    visible(&dir, &b.session)?
        .map(|file| decode(file, b))
        .transpose()
}

fn visible(dir: &File, id: &str) -> Result<Option<File>, Error> {
    let name = format!("{id}.json");
    match existing(dir, &name)? {
        Some(file) => Ok(Some(file)),
        None => after_missing(dir, &name, id),
    }
}

fn after_missing(dir: &File, name: &str, id: &str) -> Result<Option<File>, Error> {
    let Some(marker) = existing(dir, &format!("{id}.lock"))? else {
        return Ok(None);
    };
    safe(&marker, false)?;
    if marker.metadata().map_err(|_| Error::Io)?.len() == 0 {
        return Err(Error::Busy);
    }
    // The writer publishes the log before marking. An initial miss can
    // overlap creation, so only a second miss is corruption.
    existing(dir, name)?.map(Some).ok_or(Error::Corrupt)
}

// flock belongs to the open file description. Closing this descriptor alone
// leaves a passive fork/dup copy in control until its last close.
struct HeldLock(File);

impl HeldLock {
    fn acquire(marker: File) -> Result<Self, Error> {
        marker.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => Error::Busy,
            _ => Error::Io,
        })?;
        let held = Self(marker);
        #[cfg(test)]
        release::observe(&held.0);
        Ok(held)
    }
}

impl Drop for HeldLock {
    fn drop(&mut self) {
        // On failure closing the file is still the last available fallback.
        let _ = self.0.unlock();
    }
}

#[cfg(test)]
mod release;

impl Storage {
    pub(super) fn open(path: &Path, b: &Binding) -> Result<Self, Error> {
        let root = std::path::absolute(path).map_err(|_| Error::Io)?;
        let (dir, base) = directory(&root, b)?;
        let lock = options()
            .write(true)
            .create(true)
            .mode(0o600)
            .open(base.join(format!("{}.lock", b.session)))
            .map_err(|_| Error::Io)?;
        safe(&lock, false)?;
        let lock = HeldLock::acquire(lock)?;
        let path = base.join(format!("{}.json", b.session));
        Ok(Self {
            root,
            ancestry: vec![],
            published: None,
            #[cfg(test)]
            replace_after_publish: false,
            dir,
            lock,
            path,
            #[cfg(test)]
            fail_sync: false,
        })
    }
    pub(super) fn load(&mut self, b: &Binding) -> Result<Vec<Entry>, Error> {
        let marked = self.check_marker()?;
        let file = match options().open(&self.path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => {
                if marked {
                    return Err(Error::Corrupt);
                }
                self.save(b, &[], None)?;
                return Ok(vec![]);
            }
            Err(_) => return Err(Error::Io),
        };
        let bytes = read_log(&file)?;
        let history = parse(&bytes, b)?;
        self.ancestry = history.ancestry;
        let entries = history.entries;
        self.mark()?;
        self.published = Some(Published::new(file, &bytes));
        self.verify()?;
        Ok(entries)
    }
    fn mark(&self) -> Result<(), Error> {
        if self.lock.0.metadata().map_err(|_| Error::Io)?.len() == 0 {
            (&self.lock.0)
                .write_all(b"1")
                .and_then(|_| self.lock.0.sync_all())
                .map_err(|_| Error::Io)?;
        }
        Ok(())
    }
    pub(super) fn save(
        &mut self,
        b: &Binding,
        entries: &[Entry],
        action: Option<&Action>,
    ) -> Result<(), Error> {
        let bytes = encode_log(b, &self.ancestry, entries)?;
        let budget = match action {
            Some(Action::Settled { .. } | Action::Finish { .. }) => LIMIT,
            // op <= 256, note/call <= 512 bytes, at most six bytes per
            // escaped input byte. Unresolved is only reachable after
            // approval (28 MiB ceiling). Leave 6 KiB for Settled after Note.
            Some(Action::Note { .. }) => LIMIT - 6144,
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
        // The old log must still be the one this writer started with.
        self.verify()?;
        let candidate = tmp.persist(&self.path).map_err(|_| Error::Io)?;
        #[cfg(test)]
        if self.replace_after_publish {
            let other = tempfile::NamedTempFile::new_in(self.path.parent().ok_or(Error::Io)?)
                .map_err(|_| Error::Io)?;
            other.persist(&self.path).map_err(|_| Error::Io)?;
        }
        #[cfg(test)]
        if self.fail_sync {
            return Err(Error::Io);
        }
        self.dir.sync_all().map_err(|_| Error::Io)?;
        if self.published.is_none() {
            self.mark()?;
        }
        let published = Published::new(candidate, &bytes);
        self.verify_published(&published)?;
        self.published = Some(published);
        Ok(())
    }
}
pub(super) fn checksum(b: &Binding, entries: &[Entry]) -> Result<String, Error> {
    let mut hash = Sha256::new();
    serde_json::to_writer(&mut hash, &(b, entries)).map_err(|_| Error::Io)?;
    Ok(format!("{:x}", hash.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::Session;
    use std::{borrow::Cow, fs};

    fn fixture() -> (tempfile::TempDir, Binding) {
        let dir = tempfile::Builder::new()
            .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .tempdir()
            .unwrap();
        let binding = Binding {
            session: "reader".into(),
            workspace: "local".into(),
            product: "notes".into(),
            model: "offline".into(),
        };
        (dir, binding)
    }

    #[test]
    fn inspection_distinguishes_root_rejection_from_system_errors() {
        for e in [
            Errno::ACCESS,
            Errno::PERM,
            Errno::NOENT,
            Errno::NOTDIR,
            Errno::LOOP,
        ] {
            assert_eq!(read_error(e), Error::Denied);
        }
        for e in [Errno::IO, Errno::MFILE, Errno::NFILE, Errno::NOSYS] {
            assert_eq!(read_error(e), Error::Io);
        }
    }

    #[test]
    fn initial_miss_can_race_a_completed_creation() {
        let (home, binding) = fixture();
        let base = read_root(home.path(), &binding).unwrap();
        let log = "reader.json";
        assert!(existing(&base, log).unwrap().is_none());
        let mut writer = Session::open(home.path(), binding.clone()).unwrap();
        let first = after_missing(&base, log, &binding.session)
            .unwrap()
            .unwrap();
        assert_eq!(first.metadata().unwrap().nlink(), 1);
        writer
            .apply(
                "1",
                Action::Begin {
                    prompt: "draft".into(),
                },
            )
            .unwrap();
        assert_eq!(decode(first, &binding).err(), Some(Error::Busy));
        let second = after_missing(&base, log, &binding.session)
            .unwrap()
            .unwrap();
        assert_eq!(
            decode(second, &binding).unwrap().entries,
            writer.since(0).unwrap()
        );
    }

    #[test]
    fn inspection_checks_format_and_replays_even_with_a_matching_digest() {
        let (home, binding) = fixture();
        drop(Session::open(home.path(), binding.clone()).unwrap());
        let file = home.path().join("reader.json");
        let first = Entry {
            sequence: 1,
            op: "begin".into(),
            action: Action::Begin {
                prompt: "draft".into(),
            },
        };
        for (format, entries, error) in [
            (2, vec![], Error::Version),
            (
                1,
                vec![
                    first.clone(),
                    Entry {
                        sequence: 2,
                        action: Action::Interrupt,
                        ..first.clone()
                    },
                ],
                Error::Corrupt,
            ),
            (
                1,
                vec![Entry {
                    sequence: 2,
                    ..first.clone()
                }],
                Error::Corrupt,
            ),
            (
                1,
                vec![Entry {
                    action: Action::Interrupt,
                    ..first.clone()
                }],
                Error::Corrupt,
            ),
            (
                1,
                vec![
                    first.clone(),
                    Entry {
                        sequence: 2,
                        ..first
                    },
                ],
                Error::Corrupt,
            ),
        ] {
            let bytes = serde_json::to_vec(&Log {
                format,
                digest: checksum(&binding, &entries).unwrap(),
                binding: Cow::Borrowed(&binding),
                entries: Cow::Borrowed(&entries),
            })
            .unwrap();
            fs::write(&file, &bytes).unwrap();
            assert_eq!(Session::inspect(home.path(), &binding).err(), Some(error));
            assert_eq!(fs::read(&file).unwrap(), bytes);
        }
    }
}
