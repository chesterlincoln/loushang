//! Single-use creation in an existing directory of an authorized Git project.
//!
//! All operations block. Neither the Git observation nor a proposal grants
//! approval. New files never extend the original workspace input list.
//! On Unknown or a lost response, stop and reconcile the original intent.
use super::{
    Cancellation, Digest, Error as LocalError, File, FileLock, MAX_FILE, Metadata, Mode, OFlags,
    Path, Permissions, PermissionsExt, SAFE, Sha256, Snapshot, TOTAL, Workspace, git, hash,
    identity, openat, path_error, valid, visible,
};
use access::{Location, Mark, entry, location};
use std::os::unix::fs::MetadataExt;

mod access;
mod install;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::fixture as sample_repository;
type R<T> = Result<T, Error>;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Workspace(LocalError),
    Git(git::InspectError),
}
impl From<LocalError> for Error {
    fn from(e: LocalError) -> Self {
        Self::Workspace(e)
    }
}
impl From<git::InspectError> for Error {
    fn from(e: git::InspectError) -> Self {
        match e {
            git::InspectError::Workspace(workspace) => workspace.into(),
            other => Self::Git(other),
        }
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Workspace(e) => write!(f, "create: {e}"),
            Self::Git(e) => write!(f, "create: {e}"),
        }
    }
}
impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Workspace(e) => Some(e),
            Self::Git(e) => Some(e),
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub enum Presence {
    /// No entry at observation time.
    Absent,
    /// Includes foreign objects and unconfirmed publication.
    Occupied,
    /// Same observed object, metadata and digest as our confirmed publication.
    MatchesCreation,
}
fn active(cancel: &Cancellation) -> R<()> {
    if cancel.is_cancelled() {
        Err(LocalError::Cancelled.into())
    } else {
        Ok(())
    }
}
/// One explicit, in-memory create grant bound to the original Workspace.
pub struct Target {
    scope: uuid::Uuid,
    nonce: uuid::Uuid,
    name: String,
    dir: Location,
    git: [u8; 32],
    fingerprint: String,
    spent: bool,
    witness: Option<Mark>,
    _roots: Option<super::WorkspaceRoots>,
}
/// Immutable proposal. Text and preview may contain private information.
pub struct Plan {
    path: String,
    text: String,
    fingerprint: String,
    version: String,
    preview: String,
}
impl Plan {
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn preview(&self) -> &str {
        &self.preview
    }
}
/// Confirmed publication. digest() is the SHA-256 of the exact new bytes.
pub struct Created {
    path: String,
    version: String,
    digest: String,
    diff: String,
}
impl Created {
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn digest(&self) -> &str {
        &self.digest
    }
    pub fn diff(&self) -> &str {
        &self.diff
    }
}
fn snapshot(
    workspace: &Workspace,
    cancel: &Cancellation,
    mut locks: Option<&mut Vec<FileLock>>,
) -> R<Snapshot> {
    Ok(workspace.capture(|_, file| {
        if cancel.is_cancelled() {
            return Err(LocalError::Cancelled);
        }
        if let Some(held) = &mut locks {
            Workspace::input_meta(&file)?;
            let lock = FileLock::acquire(file, false)?;
            let input = Workspace::read_input(&lock.0)?;
            held.push(lock);
            Ok(input)
        } else {
            Workspace::read_input(&file)
        }
    })?)
}
impl Target {
    /// Admit one exact vacant path. The trusted host must separately
    /// authorize Git inspection, creation and verification of our own file.
    pub fn open(
        root: impl AsRef<Path>,
        workspace: &Workspace,
        path: &str,
        cancel: &Cancellation,
    ) -> R<Self> {
        active(cancel)?;
        if root.as_ref().as_os_str() != workspace.path.as_os_str()
            || !valid(path)
            || workspace.grants.contains_key(path)
            || path.split('/').any(|part| {
                part.eq_ignore_ascii_case("target") || part.eq_ignore_ascii_case("node_modules")
            })
        {
            return Err(LocalError::Denied.into());
        }
        if workspace.grants.len() >= 64 {
            return Err(LocalError::Limit.into());
        }
        let dir = location(workspace, path, cancel)?;
        if entry(
            &dir.parent,
            path.rsplit('/').next().ok_or(LocalError::Denied)?,
        )?
        .is_some()
        {
            return Err(LocalError::Conflict.into());
        }
        let t = Self {
            scope: workspace.scope,
            nonce: uuid::Uuid::new_v4(),
            name: path.into(),
            dir,
            git: git::vacancy(&workspace.root, path, cancel)?,
            fingerprint: format!(
                "{:x}",
                snapshot(workspace, cancel, None)?.version.finalize()
            ),
            spent: false,
            witness: None,
            _roots: workspace.roots.clone(),
        };
        t.verify(workspace, cancel)?;
        Ok(t)
    }
    pub fn path(&self) -> &str {
        &self.name
    }
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    fn leaf(&self) -> R<&str> {
        self.name
            .rsplit('/')
            .next()
            .ok_or(LocalError::Denied.into())
    }
    fn check(&self, workspace: &Workspace, cancel: &Cancellation) -> R<()> {
        active(cancel)?;
        if workspace.scope != self.scope {
            return Err(LocalError::Conflict.into());
        }
        Ok(())
    }
    fn verify(&self, workspace: &Workspace, cancel: &Cancellation) -> R<usize> {
        self.check(workspace, cancel)?;
        self.verify_snapshot(workspace, cancel, snapshot(workspace, cancel, None)?)
    }
    fn verify_snapshot(
        &self,
        workspace: &Workspace,
        cancel: &Cancellation,
        s: Snapshot,
    ) -> R<usize> {
        if format!("{:x}", s.version.finalize()) != self.fingerprint
            || git::vacancy(&workspace.root, &self.name, cancel)? != self.git
            || location(workspace, &self.name, cancel)?.state != self.dir.state
            || entry(&self.dir.parent, self.leaf()?)?.is_some()
        {
            return Err(LocalError::Conflict.into());
        }
        active(cancel)?;
        Ok(s.size)
    }
    fn version(&self, text: &str) -> String {
        let mut h = Sha256::new();
        h.update(b"create/absent/0600");
        h.update(self.nonce.as_bytes());
        h.update(self.scope.as_bytes());
        h.update(self.dir.state);
        h.update(self.git);
        h.update(self.fingerprint.as_bytes());
        hash(&mut h, self.name.as_bytes());
        hash(&mut h, text.as_bytes());
        format!("{:x}", h.finalize())
    }
    /// Revalidate the original inputs without creating any directory entries.
    /// Keep this Target and the chosen Plan across approval.
    pub fn plan(&self, workspace: &Workspace, text: &str, cancel: &Cancellation) -> R<Plan> {
        self.check(workspace, cancel)?;
        if self.spent {
            return Err(LocalError::Conflict.into());
        }
        if text.len() > MAX_FILE {
            return Err(LocalError::Limit.into());
        }
        if text.contains('\0') {
            return Err(LocalError::Denied.into());
        }
        if self.verify(workspace, cancel)? + text.len() > TOTAL {
            return Err(LocalError::Limit.into());
        }
        let ending = if text.is_empty() {
            "空文件"
        } else if text.ends_with('\n') {
            "末尾有 LF"
        } else {
            "末尾无 LF"
        };
        let mut preview = format!(
            "只新建 {}，此前缺席，0600，{} 字节，{ending}，SHA-256 {:x}\n--- /dev/null\n+++ b/{}\n",
            self.name,
            text.len(),
            Sha256::digest(text),
            self.name
        );
        for line in text.split_terminator('\n') {
            active(cancel)?;
            preview.push('+');
            preview.push_str(&visible(line));
            preview.push('\n')
        }
        let plan = Plan {
            path: self.name.clone(),
            text: text.into(),
            fingerprint: self.fingerprint.clone(),
            version: self.version(text),
            preview,
        };
        active(cancel)?;
        Ok(plan)
    }
    /// Inspect current occupancy, even after a failed attempt. Matching a
    /// receipt proves neither uninterrupted ownership nor authority to undo.
    pub fn observe(&self, workspace: &Workspace, cancel: &Cancellation) -> R<Presence> {
        self.check(workspace, cancel)?;
        if location(workspace, &self.name, cancel)?.objects != self.dir.objects {
            return Err(LocalError::Conflict.into());
        }
        let result = match entry(&self.dir.parent, self.leaf()?)? {
            None => Presence::Absent,
            Some(f) => match &self.witness {
                Some(mark) if mark.matches(workspace, &f)? => Presence::MatchesCreation,
                _ => Presence::Occupied,
            },
        };
        active(cancel)?;
        Ok(result)
    }
    /// After approval and durable intent, attempt one publication. Even Busy
    /// consumes this Target for execution. Reconcile Unknown before any retry.
    pub fn execute(
        &mut self,
        workspace: &mut Workspace,
        plan: Plan,
        cancel: &Cancellation,
    ) -> R<Created> {
        let spent = std::mem::replace(&mut self.spent, true);
        if workspace.pending.is_some() {
            return Err(LocalError::Busy.into());
        }
        if spent {
            active(cancel)?;
            return Err(LocalError::Conflict.into());
        }
        if self.scope == workspace.scope {
            workspace.latest.take();
        }
        self.check(workspace, cancel)?;
        if plan.path != self.name
            || plan.fingerprint != self.fingerprint
            || plan.version != self.version(&plan.text)
        {
            return Err(LocalError::Conflict.into());
        }
        self.publish(workspace, plan, cancel)
    }
}
