//! The on-disk format is private. UI messages must never be decoded as this type.
use super::{Action, Binding, Entry, Error, valid_id};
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
        unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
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
use super::continuation;
mod branch;
pub use branch::{Ancestor, ForkPoint};
pub(super) struct History {
    pub(super) managed_from: Option<u64>,
    pub(super) binding: Binding,
    pub(super) entries: Vec<Entry>,
    pub(super) ancestry: Vec<Ancestor>,
}

fn byte_limit(action: Option<&Action>) -> usize {
    match action {
        Some(Action::Settled { .. } | Action::Finish { .. }) => LIMIT,
        // op <= 256, note/call <= 512 bytes, at most six bytes per
        // escaped input byte. Unresolved is only reachable after
        // approval (28 MiB ceiling). Leave 6 KiB for Settled after Note.
        Some(Action::Note { .. }) => LIMIT - 6144,
        Some(Action::Interrupt) => LIMIT - 4096,
        Some(Action::Result { .. }) => LIMIT - 8192,
        _ => LIMIT - RESERVE,
    }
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
#[cfg(test)]
mod input_replay;
mod inputs;
pub use discovery::{ResumeSelection, Retirement, SessionDirectory, SessionSummary, retention};
mod identity;
pub(super) use identity::Origin;
use identity::Published;

pub(super) struct Storage {
    pub(super) managed_from: Option<u64>,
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
pub(super) fn safe(file: &File, dir: bool) -> Result<(), Error> {
    let m = file.metadata().map_err(|_| Error::Io)?;
    // A reader may already hold the old inode of an atomic replacement.
    if !dir && m.is_file() && m.nlink() == 0 {
        return Err(Error::Busy);
    }
    let valid = if dir {
        m.is_dir() && private(&m)
    } else {
        private_file(&m)
    };
    valid.then_some(()).ok_or(Error::Denied)
}

fn private_file(m: &std::fs::Metadata) -> bool {
    m.is_file() && m.nlink() == 1 && private(m)
}

fn private(m: &std::fs::Metadata) -> bool {
    m.uid() == rustix::process::getuid().as_raw() && m.mode() & 0o077 == 0
}
pub(super) fn options() -> OpenOptions {
    let mut o = OpenOptions::new();
    o.read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    o
}
pub(super) fn validate(b: &Binding) -> Result<(), Error> {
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
            Action::Input(_) => return 8,
            Action::Rename { .. } => format = 3,
            Action::Note { .. } | Action::Settled { .. } => format = format.max(2),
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
    if matches!(header.format, 4 | continuation::FORMAT) {
        return branch::decode(bytes, expected);
    }
    if !matches!(header.format, 1..=3 | 8) {
        return Err(Error::Version);
    }
    let log: Log = serde_json::from_slice(bytes).map_err(|_| Error::Corrupt)?;
    decode_root(log, expected)
}

fn decode_root(log: Log<'_>, expected: Option<&Binding>) -> Result<History, Error> {
    let legacy_resolution = log.format >= 2
        && log
            .entries
            .iter()
            .any(|e| matches!(e.action, Action::Resolve { .. }));
    if log.format != format(&log.entries) || legacy_resolution {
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
        managed_from: None,
        binding: log.binding.into_owned(),
        entries: log.entries.into_owned(),
        ancestry: vec![],
    })
}

pub(super) fn read_error(e: Errno) -> Error {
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

// Existing journals must be private even if this call will refuse to open them.
fn reject_orphan(dir: &File, name: &str) -> Result<(), Error> {
    if let Some(file) = existing(dir, name)? {
        safe(&file, false)?;
        return Err(Error::Stale);
    }
    Ok(())
}

// Once we have observed an empty reservation we must not recover work
// completed by a different initializer while we were acquiring the lock.
fn lock_observed(marker: File, empty: bool) -> Result<HeldLock, Error> {
    let lock = HeldLock::acquire(marker)?;
    if empty && lock.0.metadata().map_err(|_| Error::Io)?.len() != 0 {
        return Err(Error::Busy);
    }
    Ok(lock)
}

fn writer_marker(dir: &File, base: &Path, id: &str) -> Result<HeldLock, Error> {
    let path = base.join(format!("{id}.lock"));
    match options().write(true).open(&path) {
        Ok(file) => {
            safe(&file, false)?;
            let empty = file.metadata().map_err(|_| Error::Io)?.len() == 0;
            #[cfg(test)]
            tests::after_observation();
            lock_observed(file, empty)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => {
            reject_orphan(dir, &format!("{id}.json"))?;
            reject_orphan(dir, &format!("{id}.inputs"))?;
            create_marker(&path)
        }
        Err(_) => Err(Error::Io),
    }
}

fn create_marker(path: &Path) -> Result<HeldLock, Error> {
    reserve_marker(path).map_err(|error| match error {
        Error::Conflict => Error::Busy,
        other => other,
    })
}

fn occupied(e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::AlreadyExists {
        Error::Conflict
    } else {
        Error::Io
    }
}

// A restrictive umask may have removed either owner bit. Only adjust our
// own fresh, empty file by descriptor, before taking a lock or writing data.
fn protect(tmp: &tempfile::NamedTempFile) -> Result<(), Error> {
    const MODE: u32 = 0o600;
    let file = tmp.as_file();
    file.set_permissions(std::fs::Permissions::from_mode(MODE))
        .map_err(|_| Error::Io)?;
    let m = file.metadata().map_err(|_| Error::Io)?;
    if !private_file(&m) || m.mode() & 0o7777 != MODE {
        return Err(Error::Denied);
    }
    Ok(())
}

fn stage_bytes(dir: &Path, bytes: &[u8]) -> Result<tempfile::NamedTempFile, Error> {
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| Error::Io)?;
    protect(&tmp)?;
    tmp.write_all(bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| Error::Io)?;
    Ok(tmp)
}

// Both creation paths must lock before the final marker name is visible.
fn reserve_marker(path: &Path) -> Result<HeldLock, Error> {
    let dir = path.parent().ok_or(Error::Io)?;
    let marker = tempfile::NamedTempFile::new_in(dir).map_err(|e| match e.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => Error::Denied,
        _ => Error::Io,
    })?;
    protect(&marker)?;
    let (file, temporary) = marker.into_parts();
    let lock = HeldLock::acquire(file)?;
    temporary
        .persist_noclobber(path)
        .map_err(|e| occupied(e.error))?;
    #[cfg(test)]
    tests::after_publication();
    Ok(lock)
}

fn no_queue(dir: &File, session: &str) -> Result<(), Error> {
    if existing(dir, &format!("{session}.inputs"))?.is_some() {
        return Err(Error::Stale);
    }
    Ok(())
}

impl Storage {
    pub(super) fn require_absent_queue(&self, session: &str) -> Result<(), Error> {
        no_queue(&self.dir, session)
    }
    pub(super) fn open(path: &Path, b: &Binding) -> Result<Self, Error> {
        let root = std::path::absolute(path).map_err(|_| Error::Io)?;
        let (dir, base) = directory(&root, b)?;
        let lock = writer_marker(&dir, &base, &b.session)?;
        let path = base.join(format!("{}.json", b.session));
        Ok(Self {
            root,
            managed_from: None,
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
        if !marked {
            reject_orphan(&self.dir, &format!("{}.inputs", b.session))?;
        }
        let Some(file) = self.open_history(marked)? else {
            self.save(b, &[], None)?;
            return Ok(vec![]);
        };
        self.load_history(file, b, marked)
    }

    fn open_history(&self, marked: bool) -> Result<Option<File>, Error> {
        match options().open(&self.path) {
            Ok(file) => Ok(Some(file)),
            Err(e) if e.kind() != ErrorKind::NotFound => Err(Error::Io),
            Err(_) if marked => Err(Error::Corrupt),
            Err(_) => Ok(None),
        }
    }

    fn load_history(&mut self, file: File, b: &Binding, marked: bool) -> Result<Vec<Entry>, Error> {
        let bytes = read_log(&file)?;
        let history = parse(&bytes, b)?;
        // Only an empty local segment may complete a missing marker here.
        // A first admission with Begin needs its own independent confirmation.
        if !marked && !history.entries.is_empty() {
            return Err(Error::Stale);
        }
        if continuation::managed(&history.ancestry, history.managed_from) {
            return Err(Error::Version);
        }
        self.ancestry = history.ancestry;
        if !marked {
            self.confirm_initial_publication()?;
        }
        self.published = Some(Published::new(file, &bytes));
        self.verify()?;
        Ok(history.entries)
    }
    // A previous process may have stopped after rename, before directory sync.
    fn confirm_initial_publication(&self) -> Result<(), Error> {
        self.sync_directory()?;
        self.mark()
    }

    fn sync_directory(&self) -> Result<(), Error> {
        #[cfg(test)]
        if self.fail_sync {
            return Err(Error::Io);
        }
        self.dir.sync_all().map_err(|_| Error::Io)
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
    fn encoded(&self, b: &Binding, entries: &[Entry]) -> Result<Vec<u8>, Error> {
        match self.managed_from {
            Some(first) => branch::encode_history(b, &self.ancestry, entries, Some(first)),
            None => encode_log(b, &self.ancestry, entries),
        }
    }
    pub(super) fn save(
        &mut self,
        b: &Binding,
        entries: &[Entry],
        action: Option<&Action>,
    ) -> Result<(), Error> {
        let bytes = self.encoded(b, entries)?;
        if bytes.len() > byte_limit(action) {
            return Err(Error::Capacity);
        }
        let tmp = self.stage_log(&bytes)?;
        let candidate = self.publish_log(tmp)?;
        self.sync_directory()?;
        if self.published.is_none() {
            self.mark()?;
        }
        self.confirm_log(candidate, &bytes)
    }

    fn stage_log(&self, bytes: &[u8]) -> Result<tempfile::NamedTempFile, Error> {
        stage_bytes(self.path.parent().ok_or(Error::Io)?, bytes)
    }

    fn publish_log(&self, tmp: tempfile::NamedTempFile) -> Result<File, Error> {
        // Check the previous log or its expected absence on first open.
        // Explicit creation uses publish_initial and cannot overwrite a name.
        self.verify()?;
        let candidate = tmp.persist(&self.path).map_err(|_| Error::Io)?;
        #[cfg(test)]
        if self.replace_after_publish {
            let other = tempfile::NamedTempFile::new_in(self.path.parent().ok_or(Error::Io)?)
                .map_err(|_| Error::Io)?;
            other.persist(&self.path).map_err(|_| Error::Io)?;
        }
        Ok(candidate)
    }

    fn confirm_log(&mut self, candidate: File, bytes: &[u8]) -> Result<(), Error> {
        let published = Published::new(candidate, bytes);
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

    // One-shot interleavings exercise the real open path without sleeps.
    type Pause = std::cell::Cell<Option<Box<dyn FnOnce()>>>;
    thread_local! {
        static OBSERVED: Pause = const { std::cell::Cell::new(None) };
        static PUBLISHED: Pause = const { std::cell::Cell::new(None) };
    }
    pub(super) fn after_observation() {
        if let Some(run) = OBSERVED.take() {
            run();
        }
    }
    pub(super) fn after_publication() {
        if let Some(run) = PUBLISHED.take() {
            run();
        }
    }

    #[test]
    fn an_observed_empty_marker_cannot_take_over_a_new_task() {
        let (home, b) = fixture();
        let root = home.path().to_owned();
        options()
            .write(true)
            .mode(0o600)
            .create_new(true)
            .open(root.join("reader.lock"))
            .unwrap();
        let other = b.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        OBSERVED.set(Some(Box::new(move || {
            let mut writer = Session::open(&root, other).unwrap();
            let pos = writer.create_inputs().unwrap().checkpoint();
            writer
                .apply(
                    "start",
                    Action::Begin {
                        prompt: "盘点".into(),
                    },
                )
                .unwrap();
            tx.send((
                pos,
                fs::read(root.join("reader.json")).unwrap(),
                fs::read(root.join("reader.inputs")).unwrap(),
            ))
            .unwrap();
        })));
        assert_eq!(
            Session::open(home.path(), b.clone()).err(),
            Some(Error::Busy)
        );
        let (pos, log, inputs) = rx.try_recv().unwrap();
        assert_eq!(fs::read(home.path().join("reader.json")).unwrap(), log);
        assert_eq!(fs::read(home.path().join("reader.inputs")).unwrap(), inputs);
        let dir = super::SessionDirectory::scan(home.path()).unwrap();
        let item = dir.summary(&b.session).unwrap();
        assert_eq!(item.state(), &crate::harness::State::Running);
        let _writer = dir
            .prepare_resume(&item)
            .unwrap()
            .resume_at_inputs(&pos)
            .unwrap();
    }

    #[test]
    fn marker_is_locked_at_first_visibility() {
        let (home, b) = fixture();
        let root = home.path().to_owned();
        let other = b.clone();
        PUBLISHED.set(Some(Box::new(move || {
            assert_eq!(fs::read(root.join("reader.lock")).unwrap(), b"");
            assert_eq!(Session::open(&root, other).err(), Some(Error::Busy));
            assert!(!root.join("reader.json").exists());
            assert!(!root.join("reader.inputs").exists());
        })));
        drop(Session::open(home.path(), b.clone()).unwrap());
        assert!(PUBLISHED.take().is_none());
        assert!(Session::open(home.path(), b).is_ok());
    }

    #[test]
    fn incomplete_publication_requires_directory_sync_before_marking() {
        let (home, b) = fixture();
        let marker = home.path().join("reader.lock");
        let log = home.path().join("reader.json");
        let mut first = Storage::open(home.path(), &b).unwrap();
        first.fail_sync = true;
        assert_eq!(first.load(&b).err(), Some(Error::Io));
        drop(first);
        let published = fs::read(&log).unwrap();
        assert_eq!(fs::read(&marker).unwrap(), b"");
        let mut next = Storage::open(home.path(), &b).unwrap();
        next.fail_sync = true;
        assert_eq!(next.load(&b).err(), Some(Error::Io));
        drop(next);
        assert_eq!(fs::read(&marker).unwrap(), b"");
        assert_eq!(fs::read(&log).unwrap(), published);
        let opened = Session::open(home.path(), b).unwrap();
        assert!(opened.since(0).unwrap().is_empty());
        assert_eq!(fs::read(marker).unwrap(), b"1");
        assert_eq!(fs::read(log).unwrap(), published);
    }

    #[test]
    fn competing_marker_is_never_reopened_by_its_creator() {
        let (home, _) = fixture();
        let marker = home.path().join("reader.lock");
        fs::write(&marker, b"1").unwrap();
        assert_eq!(create_marker(&marker).err(), Some(Error::Busy));
        assert_eq!(fs::read(marker).unwrap(), b"1");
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

    #[test]
    fn closeout_budgets_leave_room_for_the_next_required_action() {
        use crate::harness::Disposition;
        let limit = 32 * 1024 * 1024;
        let budget = |action| byte_limit(Some(&action));
        assert_eq!(byte_limit(None), 28 * 1024 * 1024);
        assert_eq!(
            budget(Action::Result {
                call: "write".into(),
                content: String::new(),
                failed: true
            }),
            limit - 8192
        );
        assert_eq!(
            budget(Action::Note {
                note: "已检查".into()
            }),
            limit - 6144
        );
        assert_eq!(budget(Action::Interrupt), limit - 4096);
        assert_eq!(
            budget(Action::Settled {
                decision: 4,
                call: "write".into(),
                outcome: Disposition::Failed
            }),
            limit
        );
        assert_eq!(
            budget(Action::Finish {
                success: false,
                reason: "停止".into()
            }),
            limit
        );
    }

    #[test]
    fn newer_formats_reject_legacy_resolutions_before_replay() {
        let (home, binding) = fixture();
        drop(Session::open(home.path(), binding.clone()).unwrap());
        let path = home.path().join("reader.json");
        let note = Action::Note {
            note: "观察".into(),
        };
        let rename = Action::Rename {
            expected: 0,
            name: "摘要".into(),
        };
        for (format, action) in [(2, note), (3, rename)] {
            let entries = vec![
                Entry {
                    sequence: 1,
                    op: "one".into(),
                    action,
                },
                Entry {
                    sequence: 2,
                    op: "two".into(),
                    action: Action::Resolve {
                        note: "旧版".into(),
                    },
                },
            ];
            let bytes = serde_json::to_vec(&Log {
                format,
                digest: checksum(&binding, &entries).unwrap(),
                binding: Cow::Borrowed(&binding),
                entries: Cow::Borrowed(&entries),
            })
            .unwrap();
            fs::write(&path, &bytes).unwrap();
            assert_eq!(
                Session::inspect(home.path(), &binding).err(),
                Some(Error::Version)
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }
}
