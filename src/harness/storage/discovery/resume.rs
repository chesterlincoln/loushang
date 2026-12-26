//! The selection is read-only. Only a successful lock and revalidation can
//! transfer it to the writer. Never use the create-or-open path here.
use super::super::{Published, Storage, existing, safe};
use super::{
    Error, File, MetadataExt, Session, SessionDirectory, SessionSnapshot, SessionSummary,
    read_error,
};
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
    /// Pin the selected history and initialized marker without taking a write lock.
    /// A legacy resolution is only available through preview.
    pub fn prepare_resume(&self, item: &SessionSummary) -> Result<ResumeSelection<'_>, Error> {
        let (view, log) = self.selected(item)?;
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

    /// Consume this selection. A live writer wins (Busy). Refresh on Stale.
    /// An I/O failure may follow an interruption write. Inspect before retrying.
    pub fn resume(self) -> Result<Session, Error> {
        let (mut disk, view) = self.acquire()?;
        disk.ancestry = view.ancestry;
        Session::attach(disk, view.binding, view.entries)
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
        source.verify()?;
        let id = &view.binding.session;
        same_file(&source.marked(id)?, &marker.0)?;
        let current = source.required_file(id, "json")?;
        same_file(&current, &log)?;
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
        Session::attach(disk, view.binding, view.entries).err(),
        Some(Error::Io)
    );
    assert_eq!(index.prepare_resume(&selected).err(), Some(Error::Stale));
    let current = index.summary("lost").unwrap();
    assert_eq!(current.state(), &State::Idle);
    let session = index.prepare_resume(&current).unwrap().resume().unwrap();
    let delta = session.since(selected.revision()).unwrap();
    assert_eq!(delta.len(), 1);
    assert_eq!(delta[0].action, Action::Interrupt);
}
