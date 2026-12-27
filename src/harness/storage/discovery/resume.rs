//! The selection is read-only. Only a successful lock and revalidation can
//! transfer it to the writer. Never use the create-or-open path here.
use super::super::inputs::read_queue;
use super::super::{Published, Storage, existing, safe};
use super::{
    Error, File, MetadataExt, Session, SessionDirectory, SessionSnapshot, SessionSummary,
    read_error,
};
use crate::harness::inputs::{Cache, Checkpoint, View, at_snapshot};
use rustix::fs::{Access, AtFlags, accessat};
use std::{io::Read, os::fd::AsRawFd, path::PathBuf};

/// A short-lived view for a trusted host. Does not reserve the session or
/// grant authority. Dropping the selection releases its two pinned files.
pub struct ResumeSelection<'a> {
    source: &'a SessionDirectory,
    view: SessionSnapshot,
    marker: File,
    log: File,
    digest: [u8; 32],
}

pub(super) fn same_file(current: &File, pinned: &File) -> Result<(), Error> {
    let key = |f: &File| {
        f.metadata()
            .map(|m| (m.dev(), m.ino()))
            .map_err(|_| Error::Io)
    };
    if key(current)? != key(pinned)? {
        return Err(Error::Stale);
    }
    Ok(())
}

impl SessionDirectory {
    fn required_file(&self, id: &str, ext: &str) -> Result<File, Error> {
        let file = existing(&self.root, &format!("{id}.{ext}"))?.ok_or(Error::Stale)?;
        safe(&file, false)?;
        Ok(file)
    }
    pub(super) fn marked(&self, id: &str) -> Result<File, Error> {
        let marker = self.required_file(id, "lock")?;
        let mut data = Vec::new();
        (&marker)
            .take(2)
            .read_to_end(&mut data)
            .map_err(|_| Error::Io)?;
        match data.as_slice() {
            b"1" => Ok(marker),
            b"" => Err(Error::Stale),
            _ => Err(Error::Corrupt),
        }
    }
    // Match the two names against their pinned objects. The caller checks
    // the log contents through this fresh descriptor before using the view.
    fn checked_log(&self, id: &str, marker: &File, log: &File) -> Result<File, Error> {
        self.verify()?;
        same_file(&self.marked(id)?, marker)?;
        let current = self.required_file(id, "json")?;
        same_file(&current, log)?;
        Ok(current)
    }

    /// Pin the selected history and initialized marker without taking a write lock.
    /// A legacy resolution is only available through preview.
    pub fn prepare_resume(&self, item: &SessionSummary) -> Result<ResumeSelection<'_>, Error> {
        let (view, log) = self.selected(item)?;
        self.pin(item, view, log)
    }

    pub(super) fn pin(
        &self,
        item: &SessionSummary,
        view: SessionSnapshot,
        log: File,
    ) -> Result<ResumeSelection<'_>, Error> {
        if item.legacy_resolution() {
            return Err(Error::Version);
        }
        let id = &view.binding.session;
        let marker = self.marked(id)?;
        same_file(&self.required_file(id, "json")?, &log)?;
        self.verify()?;
        Ok(ResumeSelection {
            source: self,
            view,
            marker,
            log,
            digest: item.fingerprint,
        })
    }
}

impl ResumeSelection<'_> {
    /// Verify the binding, history, actual workspace and control rights before resume.
    pub fn snapshot(&self) -> &SessionSnapshot {
        &self.view
    }

    /// Check the known prefix without taking the lock or recovering the session.
    /// Authorize before reading. Review every additional record independently.
    /// This observation may already be stale and cannot authorize new writes.
    pub fn preview_inputs(&self, known: &Checkpoint) -> Result<View, Error> {
        let id = &self.view.binding.session;
        self.source.verify()?;
        let bytes = read_queue(&self.source.root, &format!("{id}.inputs"))?.ok_or(Error::Stale)?;
        let current = self.source.checked_log(id, &self.marker, &self.log)?;
        Published::selected(current, self.digest)?;
        self.source.verify()?;
        let view = at_snapshot(&bytes, &self.view)?;
        view.verify_prefix(known)?;
        Ok(view)
    }

    /// For queue-enabled sessions, require the exact trusted queue head under
    /// the writer lock before recovery. A missing queue or a valid replay
    /// with a different checkpoint returns Stale. A missing or changed
    /// prefix referenced by the history can fail replay with Corrupt first.
    /// Either requires checking the original files. Recovery I/O errors
    /// can mean an unknown outcome. Recheck the trusted checkpoint on
    /// first read. Never recreate the queue or fall back to plain resume.
    pub fn resume_at_inputs(self, expected: &Checkpoint) -> Result<Session, Error> {
        Self::take_over(self.acquire()?, Some(expected))
    }

    /// Resume without a queue. Managed histories reject an unexpected queue.
    /// A live writer wins (Busy). For queue-enabled histories use
    /// resume_at_inputs with trusted progress instead. A history with
    /// committed inputs will keep returning Stale here even after refresh.
    /// An I/O failure may follow an interruption write. Inspect before retrying.
    pub fn resume(self) -> Result<Session, Error> {
        Self::take_over(self.acquire()?, None)
    }

    pub(in crate::harness) fn require_absent_queue(&self) -> Result<(), Error> {
        self.source.verify()?;
        // A missing file cannot prove absence after the log has referenced it.
        if self.view.references_inputs() {
            return Err(Error::Stale);
        }
        super::super::no_queue(&self.source.root, &self.view.binding.session)
    }

    // Take the same pinned version, without permitting an interruption.
    pub(in crate::harness) fn continue_idle(
        self,
        history: &crate::harness::HistoryCheckpoint,
        inputs: Option<&Checkpoint>,
    ) -> Result<Session, Error> {
        let (disk, view) = self.acquire()?;
        if !view.since_checkpoint(history)?.is_empty() {
            return Err(Error::Stale);
        }
        if view.state() != &crate::harness::State::Idle {
            return Err(Error::State);
        }
        if inputs.is_none() {
            disk.require_absent_queue(&view.binding.session)?;
        }
        Self::take_over((disk, view), inputs)
    }

    fn take_over(
        (mut disk, view): (Storage, SessionSnapshot),
        expected: Option<&Checkpoint>,
    ) -> Result<Session, Error> {
        let inputs = match expected {
            Some(mark) => {
                let bytes = disk.read_inputs()?.ok_or(Error::Stale)?;
                Some(Cache::checked(bytes, &view, mark)?)
            }
            None if crate::harness::continuation::managed(&view.ancestry, view.managed_from) => {
                disk.require_absent_queue(&view.binding.session)?;
                None
            }
            None => None,
        };
        disk.ancestry = view.ancestry;
        Session::attach(disk, view.binding, view.entries, inputs)
    }

    pub(super) fn acquire(self) -> Result<(Storage, SessionSnapshot), Error> {
        let Self {
            source,
            view,
            marker,
            log,
            digest,
        } = self;
        let marker = super::super::HeldLock::acquire(marker)?;
        let id = &view.binding.session;
        let current = source.checked_log(id, &marker.0, &log)?;
        accessat(
            &source.root,
            ".",
            Access::WRITE_OK | Access::EXEC_OK,
            AtFlags::EACCESS,
        )
        .map_err(|err| match err {
            rustix::io::Errno::ROFS => Error::Denied,
            _ => read_error(err),
        })?;
        let published = Published::selected(current, digest)?;
        let dir = source.root.try_clone().map_err(|_| Error::Io)?;
        let path = PathBuf::from(format!("/proc/self/fd/{}/{id}.json", dir.as_raw_fd()));
        let disk = Storage {
            managed_from: view.managed_from,
            ancestry: vec![],
            root: source.path.clone(),
            path,
            dir,
            lock: marker,
            published: Some(published),
            #[cfg(test)]
            fail_sync: false,
            #[cfg(test)]
            replace_after_publish: false,
        };
        source.verify()?;
        Ok((disk, view))
    }
}

#[cfg(test)]
#[test]
fn lost_confirmation_after_interruption_does_not_repeat_recovery() {
    check_lost_confirmation(false);
    check_lost_confirmation(true);
}

#[cfg(test)]
fn check_lost_confirmation(with_inputs: bool) {
    use crate::harness::{Action, Binding, State};
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "lost".into(),
        product: "p".into(),
        workspace: "w".into(),
        model: "m".into(),
    };
    let mut session = Session::open(home.path(), binding).unwrap();
    let checkpoint = with_inputs.then(|| session.create_inputs().unwrap().checkpoint());
    let queue = || std::fs::read(home.path().join("lost.inputs")).unwrap();
    let original = with_inputs.then(queue);
    session
        .apply(
            "begin",
            Action::Begin {
                prompt: "read".into(),
            },
        )
        .unwrap();
    drop(session);
    let index = SessionDirectory::scan(home.path()).unwrap();
    let selected = index.summary("lost").unwrap();
    let (mut disk, view) = index.prepare_resume(&selected).unwrap().acquire().unwrap();
    disk.fail_sync = true;
    assert_eq!(
        ResumeSelection::take_over((disk, view), checkpoint.as_ref()).err(),
        Some(Error::Io)
    );
    assert_eq!(index.prepare_resume(&selected).err(), Some(Error::Stale));
    let current = index.summary("lost").unwrap();
    assert_eq!(current.state(), &State::Idle);
    let next = index.prepare_resume(&current).unwrap();
    let session = match checkpoint {
        Some(mark) => next.resume_at_inputs(&mark).unwrap(),
        None => next.resume().unwrap(),
    };
    assert_eq!(with_inputs.then(queue), original);
    let delta = session.since(selected.revision()).unwrap();
    assert_eq!(delta.len(), 1);
    assert_eq!(delta[0].action, Action::Interrupt);
}
