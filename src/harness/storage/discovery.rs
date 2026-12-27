//! Discover sessions, create new ones or explicitly resume a selection.
use super::{
    Action, Binding, Digest, Error, File, MetadataExt, Path, PathBuf, Sha256, parse_log,
    private_root, read_error, read_log, valid_id, visible,
};
use crate::harness::{Session, SessionSnapshot, State};
use std::{collections::BTreeSet, io::Read, path::Component, sync::Arc};

mod create;
mod resume;
mod retirement;
pub use resume::ResumeSelection;
pub use retirement::{Retirement, retention};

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
    lineage: Vec<OriginStep>,
}

#[derive(PartialEq, Eq)]
struct OriginStep {
    id: String,
    revision: u64,
    copied: u64,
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
        self.describe(&s, fingerprint)
    }

    fn describe(
        &self,
        s: &SessionSnapshot,
        fingerprint: [u8; 32],
    ) -> Result<SessionSummary, Error> {
        let legacy = s
            .since(0)?
            .iter()
            .any(|e| matches!(e.action, Action::Resolve { .. }));
        Ok(SessionSummary {
            identity: self.identity.clone(),
            fingerprint,
            revision: s.revision(),
            lineage: s
                .ancestry()
                .iter()
                .map(|a| OriginStep {
                    id: a.session().to_owned(),
                    revision: a.revision(),
                    copied: a.entries().len() as u64,
                })
                .collect(),
            title: s.title().map(str::to_owned),
            binding: s.binding().clone(),
            state: s.state().clone(),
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
        self.replay(id, file, bytes)
    }

    fn replay(
        &self,
        id: &str,
        file: File,
        bytes: Vec<u8>,
    ) -> Result<(SessionSnapshot, [u8; 32], File), Error> {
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

// One scan budget also covers rejected and out-of-scope logs. Borrow the
// pinned queue selection only for the requested id, never for its neighbors.
pub(in crate::harness) struct Candidate<'a> {
    pub(in crate::harness) summary: SessionSummary,
    pub(in crate::harness) queue: Option<ResumeSelection<'a>>,
}

impl SessionSummary {
    pub(in crate::harness) fn parent(&self) -> Option<(&str, u64, u64)> {
        let step = self.lineage.last()?;
        Some((&step.id, step.revision, step.copied))
    }

    pub(in crate::harness) fn follows(&self, source: &Self) -> bool {
        let Some((step, prior)) = self.lineage.split_last() else {
            return false;
        };
        step.id == source.binding.session
            && self.binding.model == source.binding.model
            && prior == source.lineage
            && source.revision >= step.revision
    }

    pub(in crate::harness) fn same_version(&self, other: &Self) -> bool {
        self.binding == other.binding
            && self.revision == other.revision
            && self.fingerprint == other.fingerprint
    }
}

impl SessionDirectory {
    pub(in crate::harness) const MAX_CANDIDATES: usize = 256;
    pub(in crate::harness) const LOG_BUDGET: usize = super::LIMIT;

    pub(in crate::harness) fn check_source(
        &self,
        check: impl FnOnce(&File) -> bool,
    ) -> Result<(), Error> {
        // Surface a changed path to the lease as well. Skipping its check on
        // Stale would let a moved-back path resurrect the old registration.
        let location = self.verify();
        let permitted = check(&self.root);
        location?;
        permitted.then_some(()).ok_or(Error::Denied)
    }

    fn live_log(&self, id: &str, left: &mut usize) -> Result<Option<(File, Vec<u8>)>, Error> {
        let file = self.candidate(id)?;
        let bytes = metered(&file, left)?;
        if retirement::retired(id, &bytes)? {
            self.marked(id)?;
            return Ok(None);
        }
        Ok(Some((file, bytes)))
    }

    pub(in crate::harness) fn observe(
        &self,
        id: &str,
        left: &mut usize,
        selected: bool,
    ) -> Result<Option<Candidate<'_>>, Error> {
        let Some((file, bytes)) = self.live_log(id, left)? else {
            return Ok(None);
        };
        let (view, digest, file) = self.replay(id, file, bytes)?;
        let summary = self.describe(&view, digest)?;
        let queue = if selected && view.references_inputs() {
            Some(self.pin(&summary, view, file)?)
        } else {
            None
        };
        Ok(Some(Candidate { summary, queue }))
    }
}

// No extra probe past the aggregate limit. Published logs are immutable.
// Reject a size mismatch even if a concurrent truncation left valid JSON.
fn metered(file: &File, left: &mut usize) -> Result<Vec<u8>, Error> {
    super::safe(file, false)?;
    let len = file.metadata().map_err(|_| Error::Io)?.len();
    if len > *left as u64 {
        return Err(Error::Capacity);
    }
    let mut bytes = Vec::new();
    let read = file.take(*left as u64).read_to_end(&mut bytes);
    *left -= bytes.len();
    read.map_err(|_| Error::Io)?;
    if bytes.len() as u64 != len || file.metadata().map_err(|_| Error::Io)?.len() != len {
        return Err(Error::Stale);
    }
    Ok(bytes)
}
