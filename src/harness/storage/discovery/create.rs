//! Reserve a new ID without ever entering the recovery path.
use super::super::{Ancestor, ForkPoint, Published, Storage, encode_log, safe, validate};
use super::{Binding, Error, File, Session, SessionDirectory, read_error};
use rustix::{
    fs::{AtFlags, Mode, OFlags, openat, statat},
    io::Errno,
};
use std::{io::Write, os::fd::AsRawFd, path::PathBuf};
use tempfile::NamedTempFile;

impl SessionDirectory {
    /// Create an empty session for an already authorized, newly allocated ID.
    /// Never resumes an existing session. The scan remains unchanged.
    ///
    /// Conflict means an occupied name, Busy means contention. A failed write
    /// may have reserved the name or published data. Inspect the original
    /// request and ID before deciding how to proceed. Do not retry blindly.
    pub fn create(&self, binding: Binding) -> Result<Session, Error> {
        self.install(binding, vec![])
    }
    /// Fork an authorized selection. The source writer must be released first.
    /// On Busy or Stale inspect the original intent again. Never switch IDs on error.
    /// Only the new local history is active. The copied prefix is private.
    pub fn fork(
        &self,
        item: &super::SessionSummary,
        point: ForkPoint,
        id: &str,
    ) -> Result<Session, Error> {
        let (_parent, view) = self.prepare_resume(item)?.acquire()?;
        let (binding, ancestry) = view.split_branch(point, id)?;
        self.install(binding, ancestry)
    }
    fn install(&self, binding: Binding, ancestry: Vec<Ancestor>) -> Result<Session, Error> {
        validate(&binding)?;
        let bytes = encode_log(&binding, &ancestry, &[])?;
        self.verify()?;
        // A fresh open file description per contender. Cloning the directory
        // would share the flock and retain it for the lifetime of the scan.
        let gate = File::from(
            openat(
                &self.root,
                ".",
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .map_err(read_error)?,
        );
        Storage::lock(&gate)?;
        let id = &binding.session;
        for ext in ["lock", "json", "inputs"] {
            vacant(&gate, &format!("{id}.{ext}"))?;
        }
        let mut count = 0;
        for item in rustix::fs::Dir::read_from(&gate).map_err(read_error)? {
            let entry = item.map_err(read_error)?;
            if matches!(entry.file_name().to_bytes(), b"." | b"..") {
                continue;
            }
            count += 1;
            if count > super::DIRECTORY_LIMIT - 2 {
                return Err(Error::Capacity);
            }
        }
        self.verify()?;
        let mut storage = self.reserve(id)?;
        self.verify()?;
        storage.publish_initial(&binding, &bytes)?;
        storage.ancestry = ancestry;
        self.verify()?;
        Session::attach(storage, binding, Vec::new())
    }

    fn reserve(&self, id: &str) -> Result<Storage, Error> {
        let dir = self.root.try_clone().map_err(|_| Error::Io)?;
        let base = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        let path = base.join(format!("{id}.json"));
        // Acquire the writer lock before the marker becomes visible.
        let marker = NamedTempFile::new_in(&base).map_err(|e| match e.kind() {
            std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::ReadOnlyFilesystem => {
                Error::Denied
            }
            _ => Error::Io,
        })?;
        safe(marker.as_file(), false)?;
        Storage::lock(marker.as_file())?;
        let lock = marker
            .persist_noclobber(path.with_extension("lock"))
            .map_err(|e| occupied(e.error))?;
        Ok(Storage {
            ancestry: vec![],
            dir,
            path,
            lock,
            root: self.path.clone(),
            published: None,
            #[cfg(test)]
            fail_sync: false,
            #[cfg(test)]
            replace_after_publish: false,
        })
    }
}

fn vacant(dir: &File, name: &str) -> Result<(), Error> {
    match statat(dir, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(_) => Err(Error::Conflict),
        Err(Errno::NOENT) => Ok(()),
        Err(e) => Err(read_error(e)),
    }
}

fn occupied(e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::AlreadyExists {
        Error::Conflict
    } else {
        Error::Io
    }
}

impl Storage {
    fn publish_initial(&mut self, b: &Binding, bytes: &[u8]) -> Result<(), Error> {
        let mut tmp =
            NamedTempFile::new_in(self.path.parent().ok_or(Error::Io)?).map_err(|_| Error::Io)?;
        tmp.write_all(bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|_| Error::Io)?;
        if self.check_marker()? {
            return Err(Error::Conflict);
        }
        vacant(&self.dir, &format!("{}.inputs", b.session))?;
        let file = tmp
            .persist_noclobber(&self.path)
            .map_err(|e| occupied(e.error))?;
        #[cfg(test)]
        if self.fail_sync {
            return Err(Error::Io);
        }
        self.dir.sync_all().map_err(|_| Error::Io)?;
        self.mark()?;
        let published = Published::new(file, bytes);
        self.verify_published(&published)?;
        self.published = Some(published);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Action, State};
    use std::{fs, os::unix::fs::PermissionsExt};
    fn source() -> (tempfile::TempDir, SessionDirectory, Binding) {
        let root = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let source = SessionDirectory::scan(root.path()).unwrap();
        let binding = Binding {
            session: "test".into(),
            product: "notes".into(),
            model: "local".into(),
            workspace: "library".into(),
        };
        (root, source, binding)
    }
    #[test]
    fn concurrent_creator_between_check_and_reservation_is_never_recovered() {
        let (root, source, b) = source();
        vacant(&source.root, "test.lock").unwrap();
        let mut other = Session::open(root.path(), b.clone()).unwrap();
        other
            .apply(
                "original",
                Action::Begin {
                    prompt: "in progress".into(),
                },
            )
            .unwrap();
        drop(other);
        let before = fs::read(root.path().join("test.json")).unwrap();
        assert_eq!(source.reserve(&b.session).err(), Some(Error::Conflict));
        assert_eq!(
            Session::inspect(root.path(), &b).unwrap().unwrap().state(),
            &State::Running
        );
        assert_eq!(before, fs::read(root.path().join("test.json")).unwrap());
    }
    #[test]
    fn reservation_alone_cannot_be_reused() {
        let (root, source, b) = source();
        let storage = source.reserve(&b.session).unwrap();
        assert_eq!(
            Session::open(root.path(), b.clone()).err(),
            Some(Error::Busy)
        );
        drop(storage);
        assert_eq!(source.create(b.clone()).err(), Some(Error::Conflict));
        assert_eq!(Session::inspect(root.path(), &b).err(), Some(Error::Busy));
    }
    #[test]
    fn arriving_log_or_queue_is_preserved() {
        for name in ["test.json", "test.inputs"] {
            let (root, source, b) = source();
            let mut storage = source.reserve(&b.session).unwrap();
            let target = root.path().join(name);
            fs::write(&target, b"occupied").unwrap();
            assert_eq!(
                storage.publish_initial(&b, &encode_log(&b, &[], &[]).unwrap()),
                Err(Error::Conflict)
            );
            assert_eq!(fs::read(target).unwrap(), b"occupied");
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        }
    }
    #[test]
    fn lost_directory_sync_does_not_allow_resume_or_recreation() {
        let (root, source, b) = source();
        let mut storage = source.reserve(&b.session).unwrap();
        storage.fail_sync = true;
        assert_eq!(
            storage.publish_initial(&b, &encode_log(&b, &[], &[]).unwrap()),
            Err(Error::Io)
        );
        drop(storage);
        let now = SessionDirectory::scan(root.path()).unwrap();
        let summary = now.summary(&b.session).unwrap();
        assert_eq!(summary.revision(), 0);
        assert_eq!(now.prepare_resume(&summary).err(), Some(Error::Stale));
        assert_eq!(source.create(b).err(), Some(Error::Conflict));
    }
}
