use crate::hosting::{Error, WorkspaceRoots};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    project: Uuid,
    activation: Uuid,
}

impl Visit {
    pub fn project(&self) -> Uuid {
        self.project
    }
}

pub struct Registration {
    project: PathBuf,
    state: PathBuf,
    protected: Vec<PathBuf>,
    stamp: String,
    visit: Visit,
    active: Option<WorkspaceRoots>,
}

impl Registration {
    pub fn open(project: &Path, state: &Path, protected: &[&Path]) -> Result<Self, Error> {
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
                project: Uuid::new_v4(),
                activation: Uuid::new_v4(),
            },
            active: Some(roots),
        })
    }

    pub fn visit(&self) -> Visit {
        self.visit
    }

    fn matching(&self, visit: Visit) -> Result<(), Error> {
        if visit != self.visit {
            return Err(Error::Conflict);
        }
        Ok(())
    }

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

    pub fn reopen(&mut self, previous: Visit) -> Result<Visit, Error> {
        self.matching(previous)?;
        if self.active.is_some() {
            return Err(Error::Busy);
        }
        let protected: Vec<_> = self.protected.iter().map(PathBuf::as_path).collect();
        let roots = WorkspaceRoots::reopen(&self.project, &self.state, &protected, &self.stamp)?;
        self.visit.activation = Uuid::new_v4();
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
