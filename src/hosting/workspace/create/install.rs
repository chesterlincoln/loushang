//! Stage a private inode, publish with one no-replace link, then reconcile.
use super::*;
use access::{metadata, stamp};
use rustix::{
    fs::{AtFlags, CWD, linkat},
    io::Errno,
};
use std::{io::Write, os::fd::AsRawFd};

fn stage(parent: &File, text: &str) -> R<FileLock> {
    let file = openat(
        parent,
        ".",
        SAFE | OFlags::TMPFILE | OFlags::RDWR,
        Mode::from_raw_mode(0o600),
    )
    .map_err(|_| LocalError::Io)?;
    let mut fresh = FileLock::acquire(file.into(), true)?;
    fresh
        .0
        .write_all(text.as_bytes())
        .map_err(|_| LocalError::Io)?;
    fresh
        .0
        .set_permissions(Permissions::from_mode(0o600))
        .map_err(|_| LocalError::Io)?;
    fresh.0.sync_all().map_err(|_| LocalError::Io)?;
    Ok(fresh)
}

fn link_error(e: Errno) -> LocalError {
    match e {
        Errno::EXIST => LocalError::Conflict,
        Errno::IO | Errno::INTR => LocalError::Unknown,
        _ => LocalError::Io,
    }
}

impl Target {
    pub(super) fn publish(
        &mut self,
        workspace: &Workspace,
        plan: Plan,
        cancel: &Cancellation,
    ) -> R<Created> {
        // Keep the complete shared set and the fresh file's exclusive lock
        // until the result is settled. The name itself may not yet exist.
        let mut held = Vec::with_capacity(workspace.grants.len());
        let locked = snapshot(workspace, cancel, Some(&mut held))?;
        let size = self.verify_snapshot(workspace, cancel, locked)?;
        if plan.text.len() > MAX_FILE || size + plan.text.len() > TOTAL {
            return Err(LocalError::Limit.into());
        }
        if plan.text.contains('\0') {
            return Err(LocalError::Denied.into());
        }
        let parent = &self.dir.parent;
        let fresh = stage(parent, &plan.text)?;
        let source = format!("/proc/self/fd/{}", fresh.0.as_raw_fd());
        // Open a separate read-only description via trusted procfs. Keeping
        // the receipt alive must never prolong the publication lock.
        let reader = openat(
            CWD,
            source.as_str(),
            OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map(File::from)
        .map_err(|_| LocalError::Io)?;
        if identity(&fresh.0)? != identity(&reader)? {
            return Err(LocalError::Io.into());
        }
        let leaf = self.leaf()?;
        let digest = Sha256::digest(&plan.text);
        #[cfg(test)]
        tests::checkpoint(tests::Step::Staged);
        self.verify(workspace, cancel)?;
        #[cfg(test)]
        tests::checkpoint(tests::Step::BeforeLink);
        active(cancel)?;
        // Only follow the procfs source. Destination must be a new entry.
        // No rename, pre-created placeholder, path cleanup or retry.
        workspace.publish(|| {
            linkat(CWD, source.as_str(), parent, leaf, AtFlags::SYMLINK_FOLLOW).map_err(link_error)
        })?;
        #[cfg(test)]
        tests::checkpoint(tests::Step::Linked);
        // Every remaining failure is ambiguous. A late cancellation cannot
        // turn a completed link into an aborted attempt.
        let mark = self
            .confirm(workspace, &fresh.0, reader, &plan, digest.into())
            .map_err(|_| LocalError::Unknown)?;
        self.witness = Some(mark);
        Ok(Created {
            path: plan.path,
            version: plan.version,
            digest: format!("{digest:x}"),
            diff: plan.preview,
        })
    }

    fn confirm(
        &self,
        workspace: &Workspace,
        file: &File,
        reader: File,
        plan: &Plan,
        digest: [u8; 32],
    ) -> R<Mark> {
        let m = metadata(file)?;
        if m.mode() & 0o7777 != 0o600 || m.len() != plan.text.len() as u64 || m.nlink() != 1 {
            return Err(LocalError::Unknown.into());
        }
        let mark = Mark {
            file: reader,
            state: stamp(&m),
            digest,
        };
        file.sync_all().map_err(|_| LocalError::Unknown)?;
        self.dir
            .parent
            .sync_all()
            .map_err(|_| LocalError::Unknown)?;
        if location(workspace, &self.name, &Cancellation::new())?.objects != self.dir.objects {
            return Err(LocalError::Unknown.into());
        }
        let installed = entry(&self.dir.parent, self.leaf()?)?.ok_or(LocalError::Unknown)?;
        if !mark.matches(workspace, &installed)? {
            return Err(LocalError::Unknown.into());
        }
        Ok(mark)
    }
}
