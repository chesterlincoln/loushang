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

mod access;
mod roots;
mod write;
pub use roots::{InitError, StateLease, WorkspaceRoots};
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
    command: Option<Command>,
    scope: uuid::Uuid,
    identity: String,
    pending: Option<check::Pending>,
    // A write starts with exclusive access to clear the previous mark.
    // Publish at most once, from the still-locked installation handle.
    latest: std::sync::OnceLock<git::WriteMark>,
    #[cfg(test)]
    fail_parent_sync: bool,
    roots: Option<WorkspaceRoots>,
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

fn open_directory(path: &Path) -> rustix::io::Result<File> {
    openat(
        rustix::fs::CWD,
        path,
        SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
    )
    .map(File::from)
}
// NOFOLLOW on the full path alone does not check the ancestors. O_PATH
// traverses search-only directories without requiring directory listing.
fn revisit(path: &Path) -> Result<File, Error> {
    revisit_with(path, path_error)
}

fn revisit_with(path: &Path, classify: fn(rustix::io::Errno) -> Error) -> Result<File, Error> {
    #[cfg(test)]
    if trials::fail_reopen(path) {
        return Err(Error::Io);
    }
    use std::path::Component;
    let mut parts = path.components();
    if parts.next() != Some(Component::RootDir) {
        return Err(Error::Denied);
    }
    let flags = SAFE | OFlags::DIRECTORY | OFlags::PATH;
    let mut dir = openat(rustix::fs::CWD, "/", flags, Mode::empty()).map_err(classify)?;
    for part in parts {
        let Component::Normal(name) = part else {
            return Err(Error::Denied);
        };
        dir = openat(&dir, name, flags, Mode::empty()).map_err(classify)?;
    }
    openat(
        dir,
        ".",
        SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(classify)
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

// Keep approval fingerprints and the last target comparison in lockstep.
fn input_stamp(m: &Metadata) -> [u64; 5] {
    [
        m.dev(),
        m.ino(),
        m.mode() as u64,
        m.ctime() as u64,
        m.ctime_nsec() as u64,
    ]
}

fn attributes(file: &File) -> Result<Metadata, Error> {
    let attributes = file.metadata().map_err(|_| Error::Io)?;
    #[cfg(test)]
    if attributes.is_dir() && trials::fail_directory_stat((attributes.dev(), attributes.ino())) {
        return Err(Error::Io);
    }
    Ok(attributes)
}
fn identity(file: &File) -> Result<(u64, u64), Error> {
    let m = attributes(file)?;
    Ok((m.dev(), m.ino()))
}
fn bind_root(root: &Path, roots: Option<&WorkspaceRoots>) -> Result<(PathBuf, File), Error> {
    Ok(match roots {
        Some(owner) => (root.to_owned(), owner.project_handle()?),
        None => standalone_root(root)?,
    })
}
fn standalone_root(root: &Path) -> Result<(PathBuf, File), Error> {
    // Reject a final symlink even with a trailing slash or dot.
    // Components preserves ".." for the OS to resolve.
    let supplied: PathBuf = root.components().collect();
    let dir = open_directory(&supplied).map_err(path_error)?;
    Ok((supplied.canonicalize().map_err(|_| Error::Io)?, dir))
}
impl Workspace {
    /// Open an authorized directory and read its declared inputs. A trusted
    /// ancestor alias is resolved once. Never follow links in the stored
    /// canonical location or in an input path.
    /// For standalone use without private state. Use [WorkspaceRoots::workspace]
    /// for a host that manages private state alongside a project.
    pub fn open(
        root: impl AsRef<Path>,
        grants: Vec<Grant>,
        command: Command,
    ) -> Result<Self, Error> {
        Self::open_bound(root.as_ref(), grants, Some(command), None)
    }

    /// Open authorized inputs with the same file rules as [Self::open],
    /// without configuring a program. Planning a check returns [Error::Denied].
    ///
    /// For trusted hosts only. A read-only grant protects that existing file.
    /// Creation and Git access require their own authorization by the host.
    /// This standalone entry does not bind any private directories.
    pub fn open_files(root: impl AsRef<Path>, grants: Vec<Grant>) -> Result<Self, Error> {
        Self::open_bound(root.as_ref(), grants, None, None)
    }

    /// Configuration only. Never evidence that a check was authorized.
    pub fn can_check(&self) -> bool {
        self.command.is_some()
    }

    fn open_bound(
        root: &Path,
        grants: Vec<Grant>,
        command: Option<Command>,
        roots: Option<WorkspaceRoots>,
    ) -> Result<Self, Error> {
        let selected = access::select(grants, command.as_ref())?;
        let (path, root_fd) = bind_root(root, roots.as_ref())?;
        let key = access::binding(&path, &root_fd, &selected, command.as_ref());
        let identity = match &roots {
            Some(owner) => owner.checked(key)?,
            None => key?,
        };
        let w = Self {
            roots,
            path,
            root: root_fd,
            grants: selected,
            command,
            scope: uuid::Uuid::new_v4(),
            pending: None,
            latest: std::sync::OnceLock::new(),
            #[cfg(test)]
            fail_parent_sync: false,
            identity,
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
    // Order the actual publication against revocation, for writes and creates alike.
    fn publish(&self, run: impl FnOnce() -> Result<(), Error>) -> Result<(), Error> {
        if let Some(roots) = &self.roots {
            roots.admit(None, run)
        } else {
            run()
        }
    }
    fn replace(&self, run: impl FnOnce() -> std::io::Result<()>) -> Result<(), Error> {
        // Only definite rejection permits a normal failure. In particular, a
        // rename result lost to EINTR or EIO cannot prove the old name survived.
        self.publish(|| {
            run().map_err(|e| match e.kind() {
                std::io::ErrorKind::PermissionDenied
                | std::io::ErrorKind::ReadOnlyFilesystem
                | std::io::ErrorKind::StorageFull
                | std::io::ErrorKind::QuotaExceeded
                | std::io::ErrorKind::NotFound => Error::Io,
                _ => Error::Unknown,
            })
        })
    }
    fn guard(&self) -> Result<(), Error> {
        if let Some(roots) = &self.roots {
            roots.guard(&self.root)?;
        }
        Ok(())
    }
    fn child(&self, parent: &File, name: &str, flags: OFlags) -> Result<File, Error> {
        if self.roots.is_none() {
            return openat(parent, name, flags, Mode::empty())
                .map(File::from)
                .map_err(path_error);
        }
        use rustix::fs::{ResolveFlags, openat2};
        openat2(
            parent,
            name,
            flags,
            Mode::empty(),
            ResolveFlags::NO_XDEV | ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS,
        )
        .map(File::from)
        .map_err(roots::path_error)
    }
    fn verify_project(&self) -> Result<(), Error> {
        if let Some(roots) = &self.roots {
            return roots.guard(&self.root);
        }
        if identity(&revisit(&self.path)?)? != identity(&self.root)? {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn root_attributes(&self, root: &File) -> Result<Metadata, Error> {
        let sample = attributes(root);
        match &self.roots {
            Some(owner) => owner.checked(sample),
            None => sample,
        }
    }

    fn current_root(&self) -> Result<File, Error> {
        self.verify_project()?;
        let file = self.root.try_clone().map_err(|_| Error::Io);
        match &self.roots {
            Some(owner) => owner.checked(file),
            None => file,
        }
    }

    fn parent<'a>(&self, path: &'a str) -> Result<(File, &'a str), Error> {
        if !self.grants.contains_key(path) {
            return Err(Error::Denied);
        }
        let mut fd = self.current_root()?;
        let mut parts = path.split('/');
        let name = parts.next_back().ok_or(Error::Denied)?;
        for part in parts {
            fd = self.child(&fd, part, SAFE | OFlags::DIRECTORY | OFlags::RDONLY)?;
        }
        Ok((fd, name))
    }
    fn open_input(&self, path: &str) -> Result<File, Error> {
        let (dir, name) = self.parent(path)?;
        self.child(&dir, name, SAFE | OFlags::RDONLY)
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
        let text = Self::read_input(&self.open_input(path)?)?.0;
        self.guard()?;
        Ok(text)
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
            for n in input_stamp(&m) {
                version.update(n.to_be_bytes());
            }
            hash(&mut version, text.as_bytes());
            inputs.insert(path.into(), text);
        }
        self.guard()?;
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
        if operation == Operation::Check && !self.can_check() {
            return Err(Error::Denied);
        }
        self.plan_from(self.snapshot()?, operation)
    }
    fn preview_write(snap: &Snapshot, path: &str, text: &str) -> Result<String, Error> {
        let before = snap.inputs.get(path).ok_or(Error::Denied)?;
        let diff = similar::TextDiff::configure()
            .timeout(Duration::from_millis(200))
            .diff_lines(before.as_str(), text);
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
        if &old != before || new != text {
            return Err(Error::Conflict);
        }
        Ok(format!(
            "只替换 {path}，上限 256 KiB\n{}",
            diff.unified_diff()
                .header(&format!("a/{path}"), &format!("b/{path}"))
        ))
    }
    // Callers that already checked a snapshot must not resample after the
    // check. Preview, fingerprint and execution version share these bytes.
    fn plan_from(&self, snap: Snapshot, operation: Operation) -> Result<Plan, Error> {
        let version = self.version(&snap, &operation)?;
        let preview = match &operation {
            Operation::Write { path, text } => Self::preview_write(&snap, path, text)?,
            Operation::Check => {
                let command = self.command.as_ref().ok_or(Error::Denied)?;
                format!(
                    "只读验证 {:?}，输入 {:?}，限时 {:?}，无网络，输出各限 64 KiB，临时区和构建区各 64 MiB，不回写仓库",
                    command.argv,
                    self.files().collect::<Vec<_>>(),
                    command.timeout
                )
            }
        };
        self.guard()?;
        Ok(Plan {
            fingerprint: format!("{:x}", snap.version.finalize()),
            operation,
            version,
            preview: visible(&preview),
        })
    }
    fn check_inputs(&self, plan: &Plan) -> Result<(Command, Snapshot), Error> {
        if plan.operation != Operation::Check {
            return Err(Error::Denied);
        }
        let command = self.command.as_ref().ok_or(Error::Denied)?;
        let snapshot = self.snapshot()?;
        if self.version(&snapshot, &plan.operation)? != plan.version {
            return Err(Error::Conflict);
        }
        Ok((command.clone(), snapshot))
    }

    /// Accept one pre-approved check. Acceptance is not proof of launch.
    pub fn start_check(&mut self, plan: Plan, cancel: &Cancellation) -> Result<Check, Error> {
        self.accept(plan, cancel, || {})
    }
    fn accept(
        &mut self,
        plan: Plan,
        cancel: &Cancellation,
        before_handoff: impl FnOnce(),
    ) -> Result<Check, Error> {
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let (command, snapshot) = self.check_inputs(&plan)?;
        self.guard()?;
        before_handoff();
        let pending =
            check::Pending::start(plan, command, snapshot.inputs, cancel, self.roots.as_ref())?;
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
        self.finish_check_receipt(check).await?.legacy()
    }

    /// Claim the original observation once, including any unresolved outcome.
    /// On Error::Unknown, retain the intent and check pending_check for debt.
    pub async fn finish_check_receipt(&mut self, check: &Check) -> Result<CheckReceipt, Error> {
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
