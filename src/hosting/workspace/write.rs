//! Lock the approved inputs, stage a private replacement, then publish once.
use super::*;
use tempfile::NamedTempFile;

struct LockedInputs {
    locks: Vec<FileLock>,
    approved: Metadata,
    original: String,
}

struct Replacement {
    file: NamedTempFile,
    lock: FileLock,
}

impl Replacement {
    fn stage(dir: &File, text: &str) -> Result<Self, Error> {
        let mut tmp = NamedTempFile::new_in(format!("/proc/self/fd/{}", dir.as_raw_fd()))
            .map_err(|_| Error::Io)?;
        let publishing =
            FileLock::acquire(tmp.as_file().try_clone().map_err(|_| Error::Io)?, true)?;
        tmp.write_all(text.as_bytes()).map_err(|_| Error::Io)?;
        Ok(Self {
            file: tmp,
            lock: publishing,
        })
    }

    fn prepare(&self, mode: u32, validate: impl Fn() -> Result<(), Error>) -> Result<(), Error> {
        // Keep staging private until the approved mode and inputs are current.
        validate()?;
        let file = self.file.as_file();
        file.set_permissions(Permissions::from_mode(mode))
            .map_err(|_| Error::Io)?;
        file.sync_all().map_err(|_| Error::Io)?;
        validate()
    }

    fn publish(self, workspace: &Workspace, name: &str) -> Result<FileLock, Error> {
        let Self { file: tmp, lock } = self;
        let dest = tmp.path().with_file_name(name);
        // Retain both generations until the commit's durability is known.
        #[cfg(test)]
        trials::checkpoint(trials::Event::BeforeReplace);
        workspace.replace(|| {
            #[cfg(test)]
            if trials::checkpoint(trials::Event::RejectReplace) {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            tmp.persist(dest).map_err(|e| e.error)?;
            #[cfg(test)]
            if trials::checkpoint(trials::Event::Replaced) {
                return Err(rustix::io::Errno::IO.into());
            }
            Ok(())
        })?;
        Ok(lock)
    }
}

impl Workspace {
    fn locked_inputs(&self, plan: &Plan, path: &str) -> Result<LockedInputs, Error> {
        // Each fresh open owns its lock. Non-blocking acquisition lets
        // overlapping read sets proceed and unwinds partial sets on failure.
        let mut held = Vec::with_capacity(self.grants.len());
        let mut approved = None;
        let mut snapshot = self.capture(|name, file| {
            // Never attempt a lock on a hard link or a special file.
            Self::input_meta(&file)?;
            let lock = FileLock::acquire(file, name == path)?;
            let input = Self::read_input(&lock.0)?;
            if name == path {
                approved = Some(input.1.clone());
            }
            held.push(lock);
            Ok(input)
        })?;
        self.check_version(plan, &snapshot)?;
        Ok(LockedInputs {
            locks: held,
            approved: approved.ok_or(Error::Denied)?,
            original: snapshot.inputs.remove(path).ok_or(Error::Denied)?,
        })
    }

    // The last full scan may have read many dependencies since this target.
    // Reopen by grant again after reading: the file descriptor pins an object,
    // not its name. Cooperative locking still matters after this check.
    fn recheck_target(
        &self,
        inputs: &LockedInputs,
        path: &str,
        dir: &File,
        cancel: &Cancellation,
    ) -> Result<(), Error> {
        let expected = input_stamp(&inputs.approved);
        let (text, meta) = Self::read_input(&self.open_input(path)?)?;
        if text != inputs.original || input_stamp(&meta) != expected {
            return Err(Error::Conflict);
        }
        self.verify_parent(path, dir)?;
        let named = Self::input_meta(&self.open_input(path)?)?;
        if input_stamp(&named) != expected {
            return Err(Error::Conflict);
        }
        running(cancel)
    }

    fn check_version(&self, plan: &Plan, snapshot: &Snapshot) -> Result<(), Error> {
        if self.version(snapshot, &plan.operation)? != plan.version {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn validate_replacement(
        &self,
        plan: &Plan,
        path: &str,
        dir: &File,
        cancel: &Cancellation,
    ) -> Result<(), Error> {
        self.check_version(plan, &self.snapshot()?)?;
        self.verify_parent(path, dir)?;
        running(cancel)
    }

    fn verify_parent(&self, path: &str, dir: &File) -> Result<(), Error> {
        if let Some(owner) = &self.roots
            && !path.contains('/')
        {
            return owner.guard(dir);
        }
        if identity(dir)? != identity(&self.parent(path)?.0)? {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn install(
        &self,
        plan: &Plan,
        inputs: &LockedInputs,
        path: &str,
        text: &str,
        cancel: &Cancellation,
        sync_parent: impl FnOnce(&File) -> std::io::Result<()>,
    ) -> Result<String, Error> {
        running(cancel)?;
        let (dir, name) = self.parent(path)?;
        let replacement = Replacement::stage(&dir, text)?;
        replacement.prepare(inputs.approved.mode() & 0o777, || {
            self.validate_replacement(plan, path, &dir, cancel)
        })?;
        self.recheck_target(inputs, path, &dir, cancel)?;
        let publishing = replacement.publish(self, name)?;
        sync_parent(&dir).map_err(|_| Error::Unknown)?;
        let after = format!("{:x}", Sha256::digest(text));
        if let Some(mark) = git::WriteMark::record(plan, path, &after, &publishing.0) {
            let _ = self.latest.set(mark);
        }
        drop(publishing);
        Ok(after)
    }

    // The private sync boundary lets tests force an ambiguous post-rename
    // result. The public path always synchronizes the actual parent directory.
    pub(super) async fn write(
        &self,
        plan: Plan,
        cancel: &Cancellation,
        sync_parent: impl FnOnce(&File) -> std::io::Result<()>,
    ) -> Result<Effect, Error> {
        running(cancel)?;
        let Operation::Write { path, text } = &plan.operation else {
            return Err(Error::Denied);
        };
        if !self.writable(path) {
            return Err(Error::Denied);
        }

        let inputs = self.locked_inputs(&plan, path)?;
        tokio::task::yield_now().await;
        let after = self.install(&plan, &inputs, path, text, cancel, sync_parent)?;
        drop(inputs.locks);
        Ok(Effect::Written {
            before: format!("{:x}", Sha256::digest(&inputs.original)),
            after,
            diff: plan.preview,
        })
    }
}

fn running(cancel: &Cancellation) -> Result<(), Error> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(())
}
