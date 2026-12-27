//! Project activation for a trusted, local, single-owner host.
//! Only synchronous local reads are supported here. Do not return roots,
//! readers, raw handles or private data to clients or plug-ins.
use crate::hosting::{Error, WorkspaceRoots};
use std::path::{Path, PathBuf};
use uuid::Uuid;

// Random identifiers distinguish visits, but never confer authority.
fn fresh() -> Result<Uuid, Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| Error::Io)?;
    Ok(uuid::Builder::from_random_bytes(bytes).into_uuid())
}

/// Selects one activation. It is not evidence of access or liveness.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    project: Uuid,
    activation: Uuid,
}

impl Visit {
    /// Stable only for the lifetime of this local registration.
    pub fn project(&self) -> Uuid {
        self.project
    }
}

/// One trusted subject's registration. The caller coordinates exclusivity
/// and keeps every retained private tree protected after deregistration.
pub struct Registration {
    project: PathBuf,
    state: PathBuf,
    protected: Vec<PathBuf>,
    stamp: String,
    visit: Visit,
    active: Option<WorkspaceRoots>,
}

impl Registration {
    /// Bind existing, approved absolute directories. Never creates missing paths.
    pub fn open(project: &Path, state: &Path, protected: &[&Path]) -> Result<Self, Error> {
        if protected.len() > 7 {
            return Err(Error::Limit);
        }
        if !project.is_absolute()
            || !state.is_absolute()
            || protected.iter().any(|p| !p.is_absolute())
        {
            return Err(Error::Denied);
        }
        let roots = WorkspaceRoots::open(project, state, protected)?;
        Ok(Self {
            project: project.into(),
            state: state.into(),
            protected: protected.iter().map(PathBuf::from).collect(),
            stamp: roots.registration_stamp()?,
            visit: Visit {
                project: fresh()?,
                activation: fresh()?,
            },
            active: Some(roots),
        })
    }

    /// Last issued visit, including while closing and after close.
    pub fn visit(&self) -> Visit {
        self.visit
    }

    fn matching(&self, visit: Visit) -> Result<(), Error> {
        if visit != self.visit {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    /// Check permission both at entry and before returning any result.
    /// The trusted caller serializes policy changes and final disclosure.
    /// Do not reenter or perform external effects in either callback.
    pub fn with_roots<T>(
        &mut self,
        visit: Visit,
        allowed: impl Fn() -> bool,
        use_roots: impl FnOnce(&WorkspaceRoots) -> Result<T, Error>,
    ) -> Result<T, Error> {
        if !allowed() {
            return Err(Error::Denied);
        }
        let outcome = self.run(visit, use_roots);
        if !allowed() {
            return Err(Error::Denied);
        }
        outcome
    }

    fn run<T>(
        &self,
        visit: Visit,
        use_roots: impl FnOnce(&WorkspaceRoots) -> Result<T, Error>,
    ) -> Result<T, Error> {
        self.matching(visit)?;
        let roots = self.active.as_ref().ok_or(Error::Conflict)?;
        roots.verify()?;
        let result = use_roots(roots);
        roots.verify()?;
        result
    }

    /// Revoke first. On Busy, drop outstanding readers and retry the same
    /// visit. On Unknown, retain the owner and reconcile before proceeding.
    pub fn close(&mut self, visit: Visit) -> Result<(), Error> {
        self.matching(visit)?;
        if let Some(roots) = self.active.take()
            && let Err((error, owner)) = roots.try_release()
        {
            self.active = Some(owner);
            return Err(error);
        }
        Ok(())
    }

    /// Only after successful close and a fresh host decision. A mismatched
    /// source or a stale visit cannot activate a new reader.
    pub fn reopen(&mut self, previous: Visit) -> Result<Visit, Error> {
        self.matching(previous)?;
        if self.active.is_some() {
            return Err(Error::Busy);
        }
        let protected: Vec<_> = self.protected.iter().map(PathBuf::as_path).collect();
        let roots = WorkspaceRoots::reopen(&self.project, &self.state, &protected, &self.stamp)?;
        self.visit.activation = fresh()?;
        self.active = Some(roots);
        Ok(self.visit)
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        if let Some(roots) = &self.active {
            roots.revoke();
        }
    }
}
