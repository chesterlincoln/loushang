//! Linux directory-relative access. Never resolve an untrusted path as a host path.
use super::*;
use rustix::fs::{Mode, OFlags, openat};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, Metadata, Permissions, TryLockError},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

const MAX_FILE: usize = 256 * 1024;
const TOTAL: usize = 4 * 1024 * 1024;
const SAFE: OFlags = OFlags::NOFOLLOW
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

#[cfg(test)]
mod read_faults;
#[cfg(test)]
mod tests;

pub mod create;
pub mod discovery;
pub mod edit;
pub mod git;

struct Snapshot {
    inputs: BTreeMap<String, String>,
    version: Sha256,
    size: usize,
}
pub struct Workspace {
    path: PathBuf,
    root: File,
    grants: BTreeMap<String, bool>,
    command: Command,
    scope: uuid::Uuid,
    identity: String,
    pending: Option<check::Pending>,
    // A write starts with exclusive access to clear the previous mark.
    // Publish at most once, from the still-locked installation handle.
    latest: std::sync::OnceLock<git::WriteMark>,
    #[cfg(test)]
    fail_parent_sync: bool,
}
fn valid(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').all(|c| {
            let s = c.to_ascii_lowercase();
            (1..=128).contains(&c.len())
                && !c.starts_with(['.', '-'])
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
                && !matches!(
                    s.as_str(),
                    "id_rsa"
                        | "id_ed25519"
                        | "credentials"
                        | "credentials.json"
                        | "secrets.json"
                        | "secrets.toml"
                )
                && ![".pem", ".key", ".p12", ".pfx", ".env"]
                    .iter()
                    .any(|ext| s.ends_with(ext))
        })
}
fn hash(h: &mut Sha256, data: &[u8]) {
    h.update((data.len() as u64).to_be_bytes());
    h.update(data);
}
fn path_error(error: rustix::io::Errno) -> Error {
    use rustix::io::Errno;
    match error {
        Errno::MFILE | Errno::NFILE | Errno::IO | Errno::NOMEM => Error::Io,
        _ => Error::Denied,
    }
}

fn directory(path: &Path) -> Result<File, Error> {
    openat(
        rustix::fs::CWD,
        path,
        SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(path_error)
}
// NOFOLLOW on the full path alone does not check the ancestors. O_PATH
// traverses search-only directories without requiring directory listing.
fn revisit(path: &Path) -> Result<File, Error> {
    use std::path::Component;
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return Err(Error::Denied);
    }
    let flags = SAFE | OFlags::DIRECTORY | OFlags::PATH;
    let mut dir = openat(rustix::fs::CWD, "/", flags, Mode::empty()).map_err(path_error)?;
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(Error::Denied);
        };
        dir = openat(&dir, name, flags, Mode::empty()).map_err(path_error)?;
    }
    openat(
        dir,
        ".",
        SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(path_error)
}

struct FileLock(File);

impl FileLock {
    fn acquire(file: File, exclusive: bool) -> Result<Self, Error> {
        if exclusive {
            file.try_lock()
        } else {
            file.try_lock_shared()
        }
        .map_err(lock_error)?;
        Ok(Self(file))
    }
}
impl Drop for FileLock {
    fn drop(&mut self) {
        // A concurrent fork may still have a duplicate until exec. Closing
        // our descriptor alone need not release this open-description lock.
        // Closing the File remains the fallback if unlocking fails.
        let _ = self.0.unlock();
    }
}

fn lock_error(error: TryLockError) -> Error {
    match error {
        TryLockError::WouldBlock => Error::Conflict,
        _ => Error::Io,
    }
}

fn identity(file: &File) -> Result<(u64, u64), Error> {
    let m = file.metadata().map_err(|_| Error::Io)?;
    Ok((m.dev(), m.ino()))
}
impl Workspace {
    /// Open an authorized directory and read its declared inputs. A trusted
    /// ancestor alias is resolved once. Never follow links in the stored
    /// canonical location or in an input path.
    pub fn open(
        root: impl AsRef<Path>,
        grants: Vec<Grant>,
        command: Command,
    ) -> Result<Self, Error> {
        if grants.len() > 64
            || command.timeout.is_zero()
            || command.timeout > Duration::from_secs(60)
            || command.argv.len() > 64
            || command.argv.iter().any(|s| s.len() > 4096)
        {
            return Err(Error::Limit);
        }
        if grants.is_empty()
            || !command.argv.first().is_some_and(|s| {
                s.strip_prefix("/usr/bin/")
                    .is_some_and(|n| !n.contains('/') && valid(n))
            })
            || command
                .argv
                .iter()
                .any(|s| s.chars().any(char::is_control) || visible(s) != *s)
        {
            return Err(Error::Denied);
        }
        let mut selected = BTreeMap::new();
        for g in grants {
            if !valid(&g.path) || selected.insert(g.path, g.writable).is_some() {
                return Err(Error::Denied);
            }
        }
        // Reject a final symlink even with a trailing slash or dot.
        // Components preserves ".." for the OS to resolve.
        let supplied: PathBuf = root.as_ref().components().collect();
        let root_fd = directory(&supplied)?;
        let path = supplied.canonicalize().map_err(|_| Error::Io)?;
        let mut binding = Sha256::new();
        hash(&mut binding, path.as_os_str().as_encoded_bytes());
        let (device, inode) = identity(&root_fd)?;
        binding.update(device.to_be_bytes());
        binding.update(inode.to_be_bytes());
        for (name, writable) in &selected {
            hash(&mut binding, name.as_bytes());
            binding.update([*writable as u8]);
        }
        for arg in &command.argv {
            hash(&mut binding, arg.as_bytes())
        }
        binding.update(command.timeout.as_nanos().to_be_bytes());
        let w = Self {
            path,
            root: root_fd,
            grants: selected,
            command,
            scope: uuid::Uuid::new_v4(),
            pending: None,
            latest: std::sync::OnceLock::new(),
            #[cfg(test)]
            fail_parent_sync: false,
            identity: format!("{:x}", binding.finalize()),
        };
        w.snapshot()?;
        Ok(w)
    }
    /// Stable across reopens with the same directory, grants and command.
    /// Describes the original binding, not a live authorization or position check.
    pub fn identity(&self) -> &str {
        &self.identity
    }
    pub fn writable(&self, path: &str) -> bool {
        self.grants.get(path) == Some(&true)
    }
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.grants.keys().map(String::as_str)
    }
    fn parent<'a>(&self, path: &'a str) -> Result<(File, &'a str), Error> {
        if !self.grants.contains_key(path) {
            return Err(Error::Denied);
        }
        if identity(&revisit(&self.path)?)? != identity(&self.root)? {
            return Err(Error::Conflict);
        }
        let mut fd = self.root.try_clone().map_err(|_| Error::Io)?;
        let mut parts = path.split('/');
        let name = parts.next_back().ok_or(Error::Denied)?;
        for part in parts {
            fd = openat(
                &fd,
                part,
                SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
                Mode::empty(),
            )
            .map_err(path_error)?
            .into();
        }
        Ok((fd, name))
    }
    fn open_input(&self, path: &str) -> Result<File, Error> {
        let (dir, name) = self.parent(path)?;
        openat(&dir, name, SAFE | OFlags::RDONLY, Mode::empty())
            .map(File::from)
            .map_err(path_error)
    }
    fn input_meta(file: &File) -> Result<Metadata, Error> {
        let m = file.metadata().map_err(|_| Error::Io)?;
        if m.nlink() == 0 {
            return Err(Error::Conflict);
        }
        if !m.is_file() || m.nlink() != 1 {
            return Err(Error::Denied);
        }
        if m.len() > MAX_FILE as u64 {
            return Err(Error::Limit);
        }
        Ok(m)
    }
    fn read_text(file: &File) -> Result<String, Error> {
        #[cfg(test)]
        let file = read_faults::source(file);
        // An incomplete sample (even an invalid prefix) cannot establish
        // an encoding error. Decode only after the bounded read succeeds.
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| match error.kind() {
                std::io::ErrorKind::PermissionDenied => Error::Denied,
                _ => Error::Io,
            })?;
        String::from_utf8(bytes).map_err(|_| Error::Denied)
    }
    fn read_input(file: &File) -> Result<(String, Metadata), Error> {
        let m = Self::input_meta(file)?;
        let text = Self::read_text(file)?;
        let end = file.metadata().map_err(|_| Error::Io)?;
        if text.len() as u64 != m.len()
            || m.ctime() != end.ctime()
            || m.ctime_nsec() != end.ctime_nsec()
        {
            return Err(Error::Conflict);
        }
        if text.contains('\0') {
            return Err(Error::Denied);
        }
        Ok((text, m))
    }
    /// Read just this grant. A failed body read returns Io except for
    /// permission denial. Invalid UTF-8 or NUL is denied. Never use a
    /// failed sample as evidence about the current contents.
    pub fn read(&self, path: &str) -> Result<String, Error> {
        Ok(Self::read_input(&self.open_input(path)?)?.0)
    }
    fn snapshot(&self) -> Result<Snapshot, Error> {
        self.capture(|_, file| Self::read_input(&file))
    }
    fn capture(
        &self,
        mut read: impl FnMut(&str, File) -> Result<(String, Metadata), Error>,
    ) -> Result<Snapshot, Error> {
        let mut version = Sha256::new();
        version.update(self.identity.as_bytes());
        let mut size = 0;
        let mut inputs = BTreeMap::new();
        for path in self.files() {
            let (text, m) = read(path, self.open_input(path)?)?;
            size += text.len();
            if size > TOTAL {
                return Err(Error::Limit);
            }
            for n in [
                m.dev(),
                m.ino(),
                m.mode() as u64,
                m.ctime() as u64,
                m.ctime_nsec() as u64,
            ] {
                version.update(n.to_be_bytes());
            }
            hash(&mut version, text.as_bytes());
            inputs.insert(path.into(), text);
        }
        Ok(Snapshot {
            inputs,
            version,
            size,
        })
    }
    pub fn fingerprint(&self) -> Result<String, Error> {
        Ok(format!("{:x}", self.snapshot()?.version.finalize()))
    }
    fn version(&self, snapshot: &Snapshot, op: &Operation) -> Result<String, Error> {
        let mut h = snapshot.version.clone();
        h.update(self.scope.as_bytes());
        if let Operation::Write { path, text } = op {
            if self.grants.get(path) != Some(&true) || text.contains('\0') {
                return Err(Error::Denied);
            }
            let before = snapshot.inputs.get(path).ok_or(Error::Denied)?;
            if text.len() > MAX_FILE || snapshot.size - before.len() + text.len() > TOTAL {
                return Err(Error::Limit);
            }
            hash(&mut h, path.as_bytes());
            hash(&mut h, text.as_bytes());
        }
        Ok(format!("{:x}", h.finalize()))
    }
    pub fn plan(&self, operation: Operation) -> Result<Plan, Error> {
        self.plan_from(self.snapshot()?, operation)
    }
    // Callers that already checked a snapshot must not resample after the
    // check. Preview, fingerprint and execution version share these bytes.
    fn plan_from(&self, snap: Snapshot, operation: Operation) -> Result<Plan, Error> {
        let version = self.version(&snap, &operation)?;
        let preview = match &operation {
            Operation::Write { path, text } => {
                let before = snap.inputs.get(path).ok_or(Error::Denied)?;
                let diff = similar::TextDiff::configure()
                    .timeout(Duration::from_millis(200))
                    .diff_lines(before, text);
                // A deadline may yield a coarser edit. Never display an incomplete edit.
                let mut old = String::new();
                let mut new = String::new();
                for change in diff.iter_all_changes() {
                    if change.tag() != similar::ChangeTag::Insert {
                        old.push_str(change.value())
                    }
                    if change.tag() != similar::ChangeTag::Delete {
                        new.push_str(change.value())
                    }
                }
                if &old != before || &new != text {
                    return Err(Error::Conflict);
                }
                format!(
                    "只替换 {path}，上限 256 KiB\n{}",
                    diff.unified_diff()
                        .header(&format!("a/{path}"), &format!("b/{path}"))
                )
            }
            Operation::Check => format!(
                "只读验证 {:?}，输入 {:?}，限时 {:?}，无网络，输出各限 64 KiB，临时区和构建区各 64 MiB，不回写仓库",
                self.command.argv,
                self.files().collect::<Vec<_>>(),
                self.command.timeout
            ),
        };
        Ok(Plan {
            fingerprint: format!("{:x}", snap.version.finalize()),
            operation,
            version,
            preview: visible(&preview),
        })
    }
    /// Accept one pre-approved check. Acceptance is not proof of launch.
    pub fn start_check(&mut self, plan: Plan, cancel: &Cancellation) -> Result<Check, Error> {
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if plan.operation != Operation::Check {
            return Err(Error::Denied);
        }
        let snapshot = self.snapshot()?;
        if self.version(&snapshot, &plan.operation)? != plan.version {
            return Err(Error::Conflict);
        }
        let pending = check::Pending::start(self.command.clone(), snapshot.inputs, cancel)?;
        let handle = pending.handle.clone();
        self.pending = Some(pending);
        Ok(handle)
    }
    /// Find this instance's uncollected check, including one already finished.
    pub fn pending_check(&self) -> Option<Check> {
        self.pending.as_ref().map(|p| p.handle.clone())
    }
    /// Dropping this wait keeps the check. On Unknown, recheck pending_check
    /// for cleanup debt and reconcile the original intent; never auto-retry.
    pub async fn finish_check(&mut self, check: &Check) -> Result<Effect, Error> {
        check::collect(&mut self.pending, check).await
    }
    /// Consume a pre-approved plan. An uncollected check takes priority
    /// (Busy). A competing write or changed input requires a fresh proposal
    /// (Conflict). Reconcile Unknown with the original intent before proceeding.
    pub async fn execute(&mut self, plan: Plan, cancel: &Cancellation) -> Result<Effect, Error> {
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if plan.operation == Operation::Check {
            let handle = self.start_check(plan, cancel)?;
            return self.finish_check(&handle).await;
        }
        self.latest.take();
        self.write(plan, cancel, |dir| {
            #[cfg(test)]
            if self.fail_parent_sync {
                return Err(std::io::Error::other("injected parent sync failure"));
            }
            dir.sync_all()
        })
        .await
    }

    // The private sync boundary lets tests force an ambiguous post-rename
    // result. The public path always synchronizes the actual parent directory.
    async fn write(
        &self,
        plan: Plan,
        cancel: &Cancellation,
        sync_parent: impl FnOnce(&File) -> std::io::Result<()>,
    ) -> Result<Effect, Error> {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let Operation::Write { path, text } = &plan.operation else {
            return Err(Error::Denied);
        };
        if !self.writable(path) {
            return Err(Error::Denied);
        }

        // Each fresh open owns its lock. Non-blocking acquisition lets
        // overlapping read sets proceed and unwinds partial sets on failure.
        let mut held = Vec::with_capacity(self.grants.len());
        let mut mode = None;
        let snapshot = self.capture(|name, file| {
            // Never attempt a lock on a hard link or a special file.
            Self::input_meta(&file)?;
            let lock = FileLock::acquire(file, name == path)?;
            let input = Self::read_input(&lock.0)?;
            if name == path {
                mode = Some(input.1.mode() & 0o777);
            }
            held.push(lock);
            Ok(input)
        })?;
        if self.version(&snapshot, &plan.operation)? != plan.version {
            return Err(Error::Conflict);
        }
        let mode = mode.ok_or(Error::Denied)?;
        let original = snapshot.inputs.get(path).ok_or(Error::Denied)?;
        let before = format!("{:x}", Sha256::digest(original));
        drop(snapshot);
        tokio::task::yield_now().await;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }

        let (dir, name) = self.parent(path)?;
        let mut tmp = tempfile::NamedTempFile::new_in(format!("/proc/self/fd/{}", dir.as_raw_fd()))
            .map_err(|_| Error::Io)?;
        let publishing =
            FileLock::acquire(tmp.as_file().try_clone().map_err(|_| Error::Io)?, true)?;
        tmp.write_all(text.as_bytes()).map_err(|_| Error::Io)?;
        let validate = || {
            if self.version(&self.snapshot()?, &plan.operation)? != plan.version
                || identity(&dir)? != identity(&self.parent(path)?.0)?
            {
                return Err(Error::Conflict);
            }
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            Ok(())
        };
        // Keep staging private until the approved mode and inputs are current.
        validate()?;
        tmp.as_file()
            .set_permissions(Permissions::from_mode(mode))
            .map_err(|_| Error::Io)?;
        tmp.as_file().sync_all().map_err(|_| Error::Io)?;
        validate()?;
        let dest = tmp.path().with_file_name(name);
        // Retain both generations until the commit's durability is known.
        tmp.persist(dest).map_err(|_| Error::Io)?;
        sync_parent(&dir).map_err(|_| Error::Unknown)?;
        let after = format!("{:x}", Sha256::digest(text));
        if let Some(mark) = git::WriteMark::record(&plan, path, &after, &publishing.0) {
            let _ = self.latest.set(mark);
        }
        drop(publishing);
        drop(held);
        Ok(Effect::Written {
            before,
            after,
            diff: plan.preview,
        })
    }
}

#[cfg(test)]
#[tokio::test]
async fn execute_checks_size_even_on_internally_corrupted_plan() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), "initial").unwrap();
    let mut w = Workspace::open(
        dir.path(),
        vec![Grant {
            path: "f".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap();
    let mut p = w
        .plan(Operation::Write {
            path: "f".into(),
            text: "ok".into(),
        })
        .unwrap();
    p.operation = Operation::Write {
        path: "f".into(),
        text: "x".repeat(256 * 1024 + 1),
    };
    assert_eq!(w.execute(p, &Cancellation::new()).await, Err(Error::Limit));
    assert_eq!(w.read("f").unwrap(), "initial");
}
