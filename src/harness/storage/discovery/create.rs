//! Reserve a new ID without ever entering the recovery path.
use super::super::{
    Ancestor, ForkPoint, Storage, admission, encode_log, occupied, reserve_marker, validate,
};
use super::{Binding, Error, File, Session, SessionDirectory, read_error};
use crate::harness::{Entry, FirstAdmission, first};
use rustix::{
    fs::{AtFlags, statat},
    io::Errno,
};
use std::{os::fd::AsRawFd, path::PathBuf};

enum Budget<'a> {
    Directory,
    Discovery,
    Queued(&'a [u8], Box<dyn FnOnce() -> Result<(), Error> + 'a>),
}

impl SessionDirectory {
    /// Create an empty session for an already authorized, newly allocated ID.
    /// Never resumes an existing session. The scan remains unchanged.
    ///
    /// Conflict means an occupied name, Busy means contention. A failed write
    /// may have reserved the name or published data. Inspect the original
    /// request and ID before deciding how to proceed. Do not retry blindly.
    pub fn create(&self, binding: Binding) -> Result<Session, Error> {
        validate(&binding)?;
        Session::initialize(binding, None, |b, entries| {
            self.install(b, entries, vec![], Budget::Directory)
        })
    }
    /// Publish one new root with its first user input. Only for a newly
    /// allocated, authorized ID. Keep the original intent on any failure.
    /// Occupation is never proof of admission. Read back using
    /// [crate::harness::SessionSnapshot::first_sequence] and independent evidence.
    pub fn create_first(
        &self,
        binding: &Binding,
        op: &str,
        prompt: &str,
    ) -> Result<FirstAdmission, Error> {
        self.first(binding, op, prompt, Budget::Discovery)
            .map(FirstAdmission)
    }

    pub(in crate::harness) fn queued_root(
        &self,
        binding: &Binding,
        op: &str,
        prompt: &str,
        inputs: &[u8],
        save: impl FnOnce() -> Result<(), Error>,
    ) -> Result<Session, Error> {
        self.first(binding, op, prompt, Budget::Queued(inputs, Box::new(save)))
    }

    fn first(
        &self,
        binding: &Binding,
        op: &str,
        prompt: &str,
        budget: Budget<'_>,
    ) -> Result<Session, Error> {
        let first = first::begin(op, prompt)?;
        validate(binding)?;
        Session::initialize(binding.clone(), Some(first), |b, entries| {
            self.install(b, entries, vec![], budget)
        })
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
        self.fork_with(item, point, id, Budget::Directory)
    }

    pub(in crate::harness) fn fork_visible(
        &self,
        item: &super::SessionSummary,
        point: ForkPoint,
        id: &str,
    ) -> Result<(), Error> {
        self.fork_with(item, point, id, Budget::Discovery).map(drop)
    }

    fn fork_with(
        &self,
        item: &super::SessionSummary,
        point: ForkPoint,
        id: &str,
        budget: Budget<'_>,
    ) -> Result<Session, Error> {
        let (_parent, view) = self.prepare_resume(item)?.acquire()?;
        let (binding, ancestry) = view.split_branch(point, id)?;
        validate(&binding)?;
        Session::initialize(binding, None, |b, entries| {
            self.install(b, entries, ancestry, budget)
        })
    }
    fn install(
        &self,
        binding: &Binding,
        entries: &[Entry],
        ancestry: Vec<Ancestor>,
        budget: Budget<'_>,
    ) -> Result<Storage, Error> {
        let bytes = encode_log(binding, &ancestry, entries)?;
        self.verify()?;
        let id = &binding.session;
        let names = if matches!(budget, Budget::Queued(..)) {
            3
        } else {
            2
        };
        let _reservation = self.reserve_names(id, names)?;
        if !matches!(budget, Budget::Directory) {
            self.check_room(bytes.len())?;
        }
        #[cfg(test)]
        admission::pause(admission::Stage::Before);
        let storage = self.install_reserved(binding, &bytes, ancestry, budget)?;
        #[cfg(test)]
        admission::pause(admission::Stage::Verified);
        storage.verify()?;
        Ok(storage)
    }

    // The caller keeps the directory reservation through final storage verification.
    fn install_reserved(
        &self,
        binding: &Binding,
        bytes: &[u8],
        ancestry: Vec<Ancestor>,
        budget: Budget<'_>,
    ) -> Result<Storage, Error> {
        self.verify()?;
        let mut storage = self.reserve(&binding.session)?;
        self.verify()?;
        // The journal and its independent proof precede the only publication
        // of Begin. Any failure leaves the original names reserved.
        let queue = if let Budget::Queued(inputs, save) = budget {
            storage.replace_inputs(None, inputs)?;
            save()?;
            Some(inputs)
        } else {
            None
        };
        storage.publish_initial(binding, bytes, queue)?;
        storage.ancestry = ancestry;
        self.verify()?;
        Ok(storage)
    }

    // Lock allocations here. The host must serialize existing writers.
    fn check_room(&self, needed: usize) -> Result<(), Error> {
        let fresh = Self::scan(&self.path)?;
        self.verify()?;
        if fresh.ids().len() >= Self::MAX_CANDIDATES {
            return Err(Error::Capacity);
        }
        let mut left = Self::LOG_BUDGET
            .checked_sub(needed)
            .ok_or(Error::Capacity)? as u64;
        for id in fresh.ids() {
            let file = fresh.candidate(id)?;
            let size = file.metadata().map_err(|_| Error::Io)?.len();
            left = left.checked_sub(size).ok_or(Error::Capacity)?;
        }
        Ok(())
    }

    fn reserve_names(&self, id: &str, names: usize) -> Result<super::super::HeldLock, Error> {
        admission::reserve(&self.root, names, |gate| {
            for ext in ["lock", "json", "inputs"] {
                vacant(gate, &format!("{id}.{ext}"))?;
            }
            Ok(())
        })
    }

    fn reserve(&self, id: &str) -> Result<Storage, Error> {
        let dir = self.root.try_clone().map_err(|_| Error::Io)?;
        let base = PathBuf::from(format!("/proc/self/fd/{}", dir.as_raw_fd()));
        let path = base.join(format!("{id}.json"));
        let lock = reserve_marker(&path.with_extension("lock"))?;
        Ok(Storage {
            managed_from: None,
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

impl Storage {
    fn publish_initial(
        &mut self,
        b: &Binding,
        bytes: &[u8],
        inputs: Option<&[u8]>,
    ) -> Result<(), Error> {
        let tmp = self.stage_log(bytes)?;
        if self.check_marker()? {
            return Err(Error::Conflict);
        }
        self.check_initial_queue(b, inputs)?;
        let file = tmp
            .persist_noclobber(&self.path)
            .map_err(|e| occupied(e.error))?;
        self.confirm_initial_publication()?;
        self.confirm_log(file, bytes)
    }
    fn check_initial_queue(&self, b: &Binding, inputs: Option<&[u8]>) -> Result<(), Error> {
        if let Some(expected) = inputs {
            if self.read_inputs()?.as_deref() != Some(expected) {
                return Err(Error::Stale);
            }
        } else {
            vacant(&self.dir, &format!("{}.inputs", b.session))?;
        }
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
                storage.publish_initial(&b, &encode_log(&b, &[], &[]).unwrap(), None),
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
            storage.publish_initial(&b, &encode_log(&b, &[], &[]).unwrap(), None),
            Err(Error::Io)
        );
        drop(storage);
        let now = SessionDirectory::scan(root.path()).unwrap();
        let summary = now.summary(&b.session).unwrap();
        assert_eq!(summary.revision(), 0);
        assert_eq!(now.prepare_resume(&summary).err(), Some(Error::Stale));
        assert_eq!(source.create(b).err(), Some(Error::Conflict));
    }

    #[test]
    fn uncertain_queue_or_begin_never_grants_a_writer() {
        use crate::harness::inputs::create_first_with_inputs;
        let (original, source_dir, b) = source();
        drop(
            create_first_with_inputs(&source_dir, &b, "first", "question", |_| true, |_| Ok(()))
                .unwrap(),
        );
        let inputs = fs::read(original.path().join("test.inputs")).unwrap();
        let log = fs::read(original.path().join("test.json")).unwrap();
        for queue_fault in [true, false] {
            let (root, dir, b) = source();
            let _guard = dir.reserve_names("test", 3).unwrap();
            let mut writer = dir.reserve("test").unwrap();
            writer.fail_sync = queue_fault;
            let result = writer.replace_inputs(None, &inputs).and_then(|_| {
                writer.fail_sync = true;
                writer.publish_initial(&b, &log, Some(&inputs))
            });
            assert_eq!(result, Err(Error::Io));
            drop(writer);
            drop(_guard);
            assert_eq!(fs::read(root.path().join("test.inputs")).unwrap(), inputs);
            assert_eq!(root.path().join("test.json").exists(), !queue_fault);
            assert_eq!(
                Session::open(root.path(), b.clone()).err(),
                Some(Error::Stale)
            );
            assert_eq!(
                create_first_with_inputs(&dir, &b, "first", "question", |_| true, |_| Ok(())).err(),
                Some(Error::Conflict)
            );
        }
    }
    #[test]
    fn all_remaining_bytes_are_usable_under_reservation() {
        let (root, source, b) = source();
        drop(source.create(b).unwrap());
        let size = fs::metadata(root.path().join("test.json")).unwrap().len() as usize;
        let _gate = source.reserve_names("child", 2).unwrap();
        let remaining = SessionDirectory::LOG_BUDGET - size;
        assert_eq!(source.check_room(remaining), Ok(()));
        assert_eq!(source.check_room(remaining + 1), Err(Error::Capacity));
        assert!(!root.path().join("child.lock").exists());
    }
}
