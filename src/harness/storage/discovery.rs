//! Discover sessions, create new ones or explicitly resume a selection.
use super::{
    Action, Binding, Digest, Error, File, MetadataExt, Path, PathBuf, Sha256, parse_log,
    private_root, read_error, read_log, valid_id, visible,
};
use crate::harness::{Session, SessionSnapshot, State};
use std::{collections::BTreeSet, path::Component, sync::Arc};

mod create;
mod resume;
mod retirement;
pub use resume::ResumeSelection;
pub use retirement::Retirement;

/// One bounded name scan. The caller must be authorized for the entire source.
/// Retains the directory, never a session write lock. Scan again to refresh.
pub struct SessionDirectory {
    path: PathBuf,
    root: File,
    identity: Arc<()>,
    ids: Vec<String>,
}

/// Sensitive selection metadata. Does not establish permission to resume or delete.
pub struct SessionSummary {
    identity: Arc<()>,
    fingerprint: [u8; 32],
    binding: Binding,
    revision: u64,
    state: State,
    legacy: bool,
    title: Option<String>,
}
impl SessionSummary {
    /// The last recorded title, if any. Escape before displaying.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
    pub fn binding(&self) -> &Binding {
        &self.binding
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    /// Stored state before recovery. This never grants execution authority.
    pub fn state(&self) -> &State {
        &self.state
    }
    /// A v1 human resolution makes even an idle session read-only.
    pub fn legacy_resolution(&self) -> bool {
        self.legacy
    }
}

impl SessionDirectory {
    /// Enumerate at most 4096 names, including unrelated entries, without reading
    /// their contents. Requires an absolute, private, symlink-free directory.
    pub fn scan(path: &Path) -> Result<Self, Error> {
        Self::scan_checked(path, |_| true)
    }

    /// Like [`Self::scan`], with an extra check by the trusted host. Calls
    /// `confirm` once on the opened private directory before listing names.
    /// A failed open skips the check. Refusal returns [`Error::Stale`] without
    /// enumeration. The host must not expose this handle to plugins.
    ///
    /// Compare with a pinned, independently authorized root. This one-time
    /// check grants no ongoing access. Retain the lease and revalidate around
    /// each operation, including creation, recovery and delivery of results.
    pub fn scan_checked(path: &Path, confirm: impl FnOnce(&File) -> bool) -> Result<Self, Error> {
        if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
            return Err(Error::Denied);
        }
        let root = private_root(path)?;
        if !confirm(&root) {
            return Err(Error::Stale);
        }
        let mut ids = BTreeSet::new();
        super::admission::scan(&root, |raw| {
            if let Ok(name) = std::str::from_utf8(raw)
                && let Some(id) = name
                    .strip_suffix(".json")
                    .or_else(|| name.strip_suffix(".lock"))
                && valid_id(id)
            {
                ids.insert(id.to_owned());
            }
        })?;
        let scan = Self {
            path: path.to_owned(),
            root,
            identity: Arc::new(()),
            ids: ids.into_iter().collect(),
        };
        scan.verify()?;
        Ok(scan)
    }
    /// Candidate IDs only. May include unreadable or incomplete sessions.
    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Validate and replay one selected file. A later selection may see newer data.
    pub fn summary(&self, id: &str) -> Result<SessionSummary, Error> {
        let (s, fingerprint, _) = self.read(id)?;
        let legacy = s
            .since(0)?
            .iter()
            .any(|e| matches!(e.action, Action::Resolve { .. }));
        Ok(SessionSummary {
            identity: self.identity.clone(),
            fingerprint,
            revision: s.revision(),
            title: s.title().map(str::to_owned),
            binding: s.binding,
            state: s.state,
            legacy,
        })
    }
    /// Revalidate the exact selection before returning raw history. On Stale,
    /// refresh the selection. A successful preview does not reserve the version.
    pub fn preview(&self, item: &SessionSummary) -> Result<SessionSnapshot, Error> {
        self.selected(item).map(|(view, _)| view)
    }
    fn selected(&self, item: &SessionSummary) -> Result<(SessionSnapshot, File), Error> {
        if !Arc::ptr_eq(&self.identity, &item.identity) {
            return Err(Error::Stale);
        }
        let (s, fingerprint, file) = self.read(&item.binding.session)?;
        if fingerprint != item.fingerprint
            || s.binding() != &item.binding
            || s.revision() != item.revision
        {
            return Err(Error::Stale);
        }
        Ok((s, file))
    }
    fn verify(&self) -> Result<(), Error> {
        resume::same_file(&private_root(&self.path)?, &self.root)
    }
    fn candidate(&self, id: &str) -> Result<File, Error> {
        self.ids
            .binary_search_by(|s| s.as_str().cmp(id))
            .map_err(|_| Error::Invalid)?;
        self.verify()?;
        visible(&self.root, id)?.ok_or(Error::Stale)
    }
    fn read(&self, id: &str) -> Result<(SessionSnapshot, [u8; 32], File), Error> {
        let file = self.candidate(id)?;
        let bytes = read_log(&file)?;
        let history = parse_log(&bytes, None)?;
        if history.binding.session != id {
            return Err(Error::Binding);
        }
        let fingerprint = Sha256::digest(&bytes).into();
        drop(bytes);
        let snapshot = Session::snapshot(history)?;
        self.verify()?;
        Ok((snapshot, fingerprint, file))
    }
}
