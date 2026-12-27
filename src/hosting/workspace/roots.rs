//! The host supplies the full protected set. Keep admission local to this binding.
mod registration;

use super::*;
use rustix::fs::{AtFlags, StatxFlags, mkdirat, statx};
use std::{
    path::Component,
    sync::{
        Arc, Mutex, Weak,
        atomic::{AtomicBool, Ordering},
    },
};

// Managed root validation distinguishes policy, resource, and creation failures.
// Keep the existing standalone path contract in the parent module.
pub(super) fn path_error(error: rustix::io::Errno) -> Error {
    use rustix::io::Errno;
    match error {
        Errno::NOENT | Errno::ACCESS | Errno::PERM | Errno::NOTDIR | Errno::LOOP | Errno::XDEV => {
            Error::Denied
        }
        Errno::NAMETOOLONG => Error::Limit,
        Errno::AGAIN | Errno::EXIST => Error::Conflict,
        _ => Error::Io,
    }
}

fn directory(path: &Path) -> Result<File, Error> {
    open_directory(path).map_err(path_error)
}

struct Pinned {
    path: PathBuf,
    fd: File,
}

fn bounded(p: &Path) -> Result<(), Error> {
    if p.as_os_str().is_empty() {
        Err(Error::Denied)
    } else if p.as_os_str().len() >= 4096 {
        Err(Error::Limit)
    } else {
        Ok(())
    }
}

fn mount(f: &File) -> Result<u64, Error> {
    let stat = statx(f, "", AtFlags::EMPTY_PATH, StatxFlags::MNT_ID).map_err(|_| Error::Io)?;
    if stat.stx_mask & StatxFlags::MNT_ID.bits() == 0 {
        return Err(Error::Io);
    }
    Ok(stat.stx_mnt_id)
}

fn same(a: &File, b: &File) -> Result<(), Error> {
    if identity(a)? != identity(b)? || mount(a)? != mount(b)? {
        return Err(Error::Conflict);
    }
    Ok(())
}

// Stop only if ".." resolves back to this object on the same mount.
fn parent_of(dir: &File, id: (u64, u64)) -> Result<Option<File>, Error> {
    let flags = SAFE | OFlags::DIRECTORY | OFlags::PATH;
    let parent = File::from(openat(dir, "..", flags, Mode::empty()).map_err(path_error)?);
    if id == identity(&parent)? && mount(dir)? == mount(&parent)? {
        return Ok(None);
    }
    Ok(Some(parent))
}

// Walk parent objects, independent of the spelling returned by canonicalize.
// Trusted mount topology is a separate installation requirement.
fn within(child: &File, ancestor: &File) -> Result<bool, Error> {
    let target = identity(ancestor)?;
    let mut dir = child.try_clone().map_err(|_| Error::Io)?;
    for _ in 0..4096 {
        let current = identity(&dir)?;
        if current == target {
            return Ok(true);
        }
        let Some(parent) = parent_of(&dir, current)? else {
            return Ok(false);
        };
        dir = parent;
    }
    Err(Error::Limit)
}

fn overlaps(
    project: &Path,
    pid: (u64, u64),
    pm: u64,
    path: &Path,
    id: (u64, u64),
    mount: u64,
) -> bool {
    path.starts_with(project)
        || project.starts_with(path)
        || path.starts_with("/usr")
        || pid == id
        || (pid.0 == id.0 && pm != mount)
}
fn is_private(dir: bool, owner: u32, current: u32, mode: u32) -> bool {
    dir && owner == current && mode & 0o7777 == 0o700
}
fn private(fd: &File) -> Result<(), Error> {
    let m = attributes(fd)?;
    if !is_private(
        m.is_dir(),
        m.uid(),
        rustix::process::getuid().as_raw(),
        m.mode(),
    ) {
        return Err(Error::Denied);
    }
    Ok(())
}

impl Pinned {
    fn project(p: &Path) -> Result<Self, Error> {
        bounded(p)?;
        let supplied: PathBuf = p.components().collect();
        let fd = directory(&supplied)?;
        let path = supplied.canonicalize().map_err(|_| Error::Io)?;
        bounded(&path)?;
        let project = Self { path, fd };
        project.verify()?;
        Ok(project)
    }

    fn verify(&self) -> Result<(), Error> {
        same(&self.fd, &revisit_with(&self.path, path_error)?)
    }

    fn separate(&self, path: &Path, fd: &File) -> Result<(), Error> {
        self.outside(path, fd)?;
        if within(&self.fd, fd)? {
            return Err(Error::Denied);
        }
        Ok(())
    }

    fn location_overlaps(&self, path: &Path, fd: &File) -> Result<bool, Error> {
        Ok(overlaps(
            &self.path,
            identity(&self.fd)?,
            mount(&self.fd)?,
            path,
            identity(fd)?,
            mount(fd)?,
        ))
    }

    // A common ancestor is fine as a creation base, never as the resulting private root.
    fn outside(&self, path: &Path, fd: &File) -> Result<(), Error> {
        if self.location_overlaps(path, fd)?
            || within(fd, &self.fd)?
            || within(fd, &directory(Path::new("/usr"))?)?
        {
            return Err(Error::Denied);
        }
        Ok(())
    }

    // Walk only existing components before deciding whether creation is safe.
    fn state(&self, p: &Path, creation: Option<&mut Creation<'_>>) -> Result<Self, Error> {
        bounded(p)?;
        let absolute = std::path::absolute(p).map_err(|_| Error::Io)?;
        bounded(&absolute)?;
        let result = self.walk(&absolute, creation)?;
        self.separate(&result.path, &result.fd)?;
        private(&result.fd)?;
        result.verify()?;
        Ok(result)
    }

    fn walk(&self, absolute: &Path, creation: Option<&mut Creation<'_>>) -> Result<Self, Error> {
        let mut path = PathBuf::from("/");
        let mut fd = directory(&path)?;
        let mut parts = absolute.components().skip(1);
        let flags = SAFE | OFlags::DIRECTORY | OFlags::PATH;
        for part in parts.by_ref() {
            match openat(&fd, part.as_os_str(), flags, Mode::empty()) {
                Ok(next) => fd = next.into(),
                Err(rustix::io::Errno::NOENT) => {
                    let creator = creation.ok_or(Error::Denied)?;
                    let suffix = std::iter::once(part).chain(parts).collect();
                    return self.create_suffix(path, fd, suffix, creator);
                }
                Err(e) => return Err(path_error(e)),
            }
            if part == Component::ParentDir {
                path.pop();
            } else {
                path.push(part);
            }
        }
        Ok(Self { path, fd })
    }

    fn create_suffix(
        &self,
        mut path: PathBuf,
        parent: File,
        suffix: Vec<Component<'_>>,
        creator: &mut Creation<'_>,
    ) -> Result<Self, Error> {
        if suffix.iter().any(|s| !matches!(s, Component::Normal(_))) {
            return Err(Error::Denied);
        }
        path.extend(&suffix);
        bounded(&path)?;
        self.outside(&path, &parent)?;
        self.verify()?;
        let fd = creator.create(parent, suffix)?;
        Ok(Self { path, fd })
    }
}

/// Numbered components refer to the host's original, validated missing suffix.
/// Only successful mkdir calls are counted. No path or content is exposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitError {
    pub reason: Error,
    pub planned: usize,
    pub created: usize,
}
impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (created {} of {} directories)",
            self.reason, self.created, self.planned
        )
    }
}
impl std::error::Error for InitError {}
type MakeDir<'a> = dyn FnMut(&File, &std::ffi::OsStr, usize) -> rustix::io::Result<()> + 'a;
struct Creation<'a> {
    mkdir: &'a mut MakeDir<'a>,
    planned: usize,
    created: usize,
}
impl Creation<'_> {
    fn create(&mut self, mut dir: File, names: Vec<Component<'_>>) -> Result<File, Error> {
        self.planned = names.len();
        for child in names {
            (self.mkdir)(&dir, child.as_os_str(), self.created).map_err(path_error)?;
            self.created += 1;
            dir = openat(
                &dir,
                child.as_os_str(),
                SAFE | OFlags::DIRECTORY | OFlags::PATH,
                Mode::empty(),
            )
            .map_err(path_error)?
            .into();
            private(&dir)?;
        }
        Ok(dir)
    }
}
fn initialize_with(
    project: &Path,
    state: &Path,
    retained: &[&Path],
    mut mkdir: impl FnMut(&File, &std::ffi::OsStr, usize) -> rustix::io::Result<()>,
) -> Result<WorkspaceRoots, InitError> {
    let mut progress = Creation {
        mkdir: &mut mkdir,
        planned: 0,
        created: 0,
    };
    WorkspaceRoots::bind(project, state, retained, Some(&mut progress)).map_err(|reason| {
        InitError {
            reason,
            planned: progress.planned,
            created: progress.created,
        }
    })
}
/// Only metadata and identity checks. This lease does not expose a file descriptor.
pub struct StateLease {
    owner: WorkspaceRoots,
}
impl StateLease {
    /// Check all roots before reading the pinned active directory metadata.
    pub fn metadata(&self) -> Result<Metadata, Error> {
        self.owner.verify()?;
        self.owner.checked(attributes(&self.owner.0.state.fd))
    }
    /// Confirm a host-opened directory before using it. Mismatch revokes the binding.
    pub fn confirm(&self, candidate: &File) -> Result<(), Error> {
        self.owner.verify()?;
        same(candidate, &self.owner.0.state.fd).inspect_err(|_| self.owner.revoke())?;
        self.owner.verify()
    }
}
// A stop request can precede the reporting deadline. Keep observing the
// receipt until collection, even after the first cancellation was sent.
struct RegisteredCheck {
    stop: Weak<Cancellation>,
    debt: Cancellation,
}

struct Binding {
    project: Pinned,
    state: Pinned,
    retained: Vec<Pinned>,
    revoked: AtomicBool,
    lost: AtomicBool,
    checks: Mutex<Vec<RegisteredCheck>>,
    remaining: Mutex<Vec<isolation::Remnant>>,
}

/// One project with a private state directory and at most seven retained roots.
#[derive(Clone)]
pub struct WorkspaceRoots(Arc<Binding>);

impl WorkspaceRoots {
    /// Open existing directories only. Supply all other private locations in
    /// `retained`. Each private root must be owned by this user and mode 0700.
    /// Keep the private trees, their ancestors, and the mount topology stable.
    pub fn open(
        project: impl AsRef<Path>,
        state: impl AsRef<Path>,
        retained: &[&Path],
    ) -> Result<Self, Error> {
        Self::bind(project.as_ref(), state.as_ref(), retained, None)
    }

    /// First use only. Never initialize a missing directory during recovery.
    pub fn initialize(
        project: impl AsRef<Path>,
        state: impl AsRef<Path>,
        retained: &[&Path],
    ) -> Result<Self, InitError> {
        initialize_with(
            project.as_ref(),
            state.as_ref(),
            retained,
            |dir, name, _| mkdirat(dir, name, Mode::RWXU),
        )
    }

    fn bind(
        project: &Path,
        state: &Path,
        retained: &[&Path],
        create: Option<&mut Creation<'_>>,
    ) -> Result<Self, Error> {
        if retained.len() > 7 {
            return Err(Error::Limit);
        }
        let project = Pinned::project(project)?;
        let mut prior = Vec::new();
        for path in retained {
            let dir = project.state(path, None)?;
            unique(&dir, &prior)?;
            prior.push(dir);
        }
        let state = project.state(state, create)?;
        unique(&state, &prior)?;
        let retained = prior;
        let roots = Self(Arc::new(Binding {
            project,
            state,
            retained,
            revoked: AtomicBool::new(false),
            lost: AtomicBool::new(false),
            checks: Mutex::new(Vec::new()),
            remaining: Mutex::new(Vec::new()),
        }));
        roots.verify()?;
        Ok(roots)
    }

    /// The original selected location, for the trusted host only. Not an access grant.
    pub fn project_path(&self) -> Result<&Path, Error> {
        self.verify()?;
        Ok(&self.0.project.path)
    }

    /// A trusted host can compare its own candidate before reading any session.
    pub fn state_dir(&self) -> Result<StateLease, Error> {
        self.verify()?;
        Ok(StateLease {
            owner: self.clone(),
        })
    }

    /// Create a separately authorized workspace whose operations honor this binding.
    pub fn workspace(&self, grants: Vec<Grant>, command: Command) -> Result<Workspace, Error> {
        Workspace::open_bound(
            self.project_path()?,
            grants,
            Some(command),
            Some(self.clone()),
        )
    }

    /// Open authorized files under this binding without enabling command execution.
    /// Write access still depends on each grant. Revoking the binding stops both modes.
    pub fn workspace_files(&self, grants: Vec<Grant>) -> Result<Workspace, Error> {
        Workspace::open_bound(self.project_path()?, grants, None, Some(self.clone()))
    }

    /// Authorize local discovery separately. No workspace access is implied.
    pub fn discovery(
        &self,
        tree: &str,
        extensions: &[&str],
    ) -> Result<discovery::Discovery, Error> {
        self.verify()?;
        discovery::Discovery::bind(&self.0.project.path, tree, extensions, Some(self.clone()))
    }

    /// Stop further admissions and signal previously accepted checks. Not a join.
    pub fn revoke(&self) {
        let checks = {
            let held = self.0.checks.lock().unwrap_or_else(|p| {
                self.0.lost.store(true, Ordering::Release);
                p.into_inner()
            });
            if held.iter().any(|check| check.debt.is_cancelled()) {
                self.0.lost.store(true, Ordering::Release);
            }
            if self.0.revoked.swap(true, Ordering::AcqRel) {
                return;
            }
            held.iter()
                .filter_map(|check| check.stop.upgrade())
                .collect::<Vec<_>>()
        };
        for token in checks {
            token.cancel();
        }
    }
    pub(in crate::hosting) fn defer(&self, remnant: isolation::Remnant) {
        self.lost();
        self.0
            .remaining
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push(remnant);
    }

    /// One cleanup pass after shutdown. No execution or receipt is retried.
    /// Success only means the recorded temporary directories are gone.
    pub fn retry_cleanup(&mut self) -> Result<(), Error> {
        if !self.0.revoked.load(Ordering::Acquire) {
            return Err(Error::Denied);
        }
        let binding = Arc::get_mut(&mut self.0).ok_or(Error::Busy)?;
        let pending = binding.remaining.get_mut().map_err(|_| Error::Unknown)?;
        pending.retain(|item| !item.remove());
        if pending.is_empty() {
            Ok(())
        } else {
            Err(Error::Unknown)
        }
    }

    /// Revoke and confirm local release only. Busy returns the owner for later
    /// collection. Unknown takes precedence and persists even after cleanup.
    pub fn try_release(self) -> Result<(), (Error, Self)> {
        self.revoke();
        if self.0.lost.load(Ordering::Acquire) {
            return Err((Error::Unknown, self));
        }
        match Arc::try_unwrap(self.0) {
            Err(inner) => Err((Error::Busy, Self(inner))),
            Ok(inner) if inner.lost.load(Ordering::Acquire) => {
                Err((Error::Unknown, Self(Arc::new(inner))))
            }
            Ok(_) => Ok(()),
        }
    }
    pub(in crate::hosting) fn retire(&self, token: &Arc<Cancellation>) {
        let key = Arc::downgrade(token);
        self.0
            .checks
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .retain(|check| !Weak::ptr_eq(&check.stop, &key));
    }
    pub(in crate::hosting) fn lost(&self) {
        self.0.lost.store(true, Ordering::Release);
        self.revoke()
    }
    // Serialize revocation with owner handoff, sandbox spawn and final execution permit.
    pub(in crate::hosting) fn admit<T>(
        &self,
        check: Option<(&Arc<Cancellation>, &Cancellation)>,
        run: impl FnOnce() -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.verify()?;
        let mut held = self.0.checks.lock().map_err(|_| Error::Unknown)?;
        self.active()?;
        let value = run()?;
        if let Some((stop, debt)) = check {
            held.push(RegisteredCheck {
                stop: Arc::downgrade(stop),
                debt: debt.clone(),
            });
        }
        Ok(value)
    }

    fn active(&self) -> Result<(), Error> {
        if self.0.checks.is_poisoned() {
            return Err(Error::Unknown);
        }
        if self.0.revoked.load(Ordering::Acquire) {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn current(&self) -> Result<(), Error> {
        self.active()?;
        self.0.project.verify()?;
        for dir in std::iter::once(&self.0.state).chain(&self.0.retained) {
            dir.verify()?;
            private(&dir.fd)?;
        }
        self.active()
    }

    /// Check every pinned location and private mode before a new use or disclosure.
    /// A failed recheck permanently revokes this instance and stops active checks.
    pub fn verify(&self) -> Result<(), Error> {
        self.checked(self.current())
    }

    // Managed project identity failures belong to this whole binding. Preserve
    // the first mechanism error, then forbid even an apparently healthy retry.
    pub(super) fn checked<T>(&self, result: Result<T, Error>) -> Result<T, Error> {
        result.map_err(|e| {
            self.revoke();
            if e == Error::Io { e } else { Error::Conflict }
        })
    }

    pub(super) fn guard(&self, root: &File) -> Result<(), Error> {
        self.verify()?;
        self.checked(same(root, &self.0.project.fd))
    }

    pub(super) fn project_handle(&self) -> Result<File, Error> {
        self.verify()?;
        self.checked(self.0.project.fd.try_clone().map_err(|_| Error::Io))
    }
}

fn unique(dir: &Pinned, others: &[Pinned]) -> Result<(), Error> {
    let key = identity(&dir.fd)?;
    for other in others {
        if key == identity(&other.fd)? {
            return Err(Error::Denied);
        }
    }
    Ok(())
}
#[cfg(test)]
#[path = "roots_tests.rs"]
mod tests;
