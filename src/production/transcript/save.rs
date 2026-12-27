use super::{ExportError, Format, export};
use crate::harness::{HistoryCheckpoint, SessionSnapshot, discovery::Grant};
use std::{fs::File, os::unix::fs::MetadataExt};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Preview,
    Publish,
}

/// Trusted, bounded host policy. Recheck the original registration, source,
/// authenticated recipient, generation, and the open directory on every call.
/// Only authorize Publish for the specific preview the user confirmed.
/// Scans, revocation and publication must be serialized by the host.
pub trait Disclosure {
    fn allow(
        &self,
        view: &SessionSnapshot,
        format: Format,
        target: &File,
        purpose: Purpose,
    ) -> Option<Grant>;
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SaveError {
    Denied,
    Stale,
    Render(ExportError),
    /// Another entry already exists. Do not overwrite or infer success.
    Occupied,
    Unavailable,
    /// Check the original intent and destination before any further action.
    Unknown,
}
impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "activity publication {self:?}")
    }
}
impl std::error::Error for SaveError {}

/// A sensitive, non-authoritative preview held only by the trusted host.
/// Dropping this value before publication leaves no file.
#[must_use]
pub struct Draft<'a> {
    text: String,
    head: HistoryCheckpoint,
    format: Format,
    target: &'a File,
    policy: &'a dyn Disclosure,
    grant: Grant,
}

/// Render only after checking disclosure. Use a dedicated, registered 0700
/// directory on a trusted local Linux filesystem. Keep its identity, access
/// and destination stable throughout the operation. Never use a workspace.
/// Recheck authority before revealing the preview or any diagnostic.
pub fn prepare<'a>(
    view: &SessionSnapshot,
    format: Format,
    target: &'a File,
    policy: &'a dyn Disclosure,
) -> Result<Draft<'a>, SaveError> {
    let grant = authorize(policy, view, format, target, Purpose::Preview)?;
    let draft = Draft {
        text: export(view, format).map_err(SaveError::Render)?,
        head: view
            .history_checkpoint(view.revision())
            .map_err(|_| SaveError::Unavailable)?,
        format,
        target,
        policy,
        grant,
    };
    draft.check(view, Purpose::Preview)?;
    Ok(draft)
}

fn authorize(
    policy: &dyn Disclosure,
    view: &SessionSnapshot,
    format: Format,
    target: &File,
    purpose: Purpose,
) -> Result<Grant, SaveError> {
    let grant = policy
        .allow(view, format, target, purpose)
        .ok_or(SaveError::Denied)?;
    if view.binding().product != grant.product || view.binding().workspace != grant.project {
        return Err(SaveError::Denied);
    }
    let meta = target.metadata().map_err(|_| SaveError::Unavailable)?;
    if !meta.is_dir()
        || meta.mode() & 0o7777 != 0o700
        || meta.uid() != rustix::process::geteuid().as_raw()
    {
        return Err(SaveError::Denied);
    }
    Ok(grant)
}

impl Draft<'_> {
    pub fn name(&self) -> &'static str {
        match self.format {
            Format::Html => "activity.html",
            Format::JsonLines => "activity.jsonl",
        }
    }
    pub fn revision(&self) -> u64 {
        self.head.revision()
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    fn check(&self, current: &SessionSnapshot, purpose: Purpose) -> Result<(), SaveError> {
        let grant = authorize(self.policy, current, self.format, self.target, purpose)?;
        if grant != self.grant {
            return Err(SaveError::Denied);
        }
        Ok(())
    }

    /// Reopen the original source for the current snapshot. Publish exactly
    /// the preview bytes, without replacement. A successful return covers
    /// directory sync, not delivery. Check read access before reporting.
    pub fn publish(self, current: &SessionSnapshot) -> Result<(), SaveError> {
        self.check(current, Purpose::Publish)?;
        let suffix = current
            .since_checkpoint(&self.head)
            .map_err(checkpoint_error)?;
        if !suffix.is_empty() {
            return Err(SaveError::Stale);
        }
        let file = stage(self.target, &self.text)?;
        self.check(current, Purpose::Publish)?;
        reveal(file, self.target, self.name())
    }
}

fn checkpoint_error(error: crate::harness::Error) -> SaveError {
    match error {
        crate::harness::Error::Stale => SaveError::Stale,
        _ => SaveError::Unavailable,
    }
}

fn stage(target: &File, text: &str) -> Result<File, SaveError> {
    use rustix::fs::{Mode, OFlags, openat};
    use std::io::Write;
    let options = OFlags::CLOEXEC | OFlags::TMPFILE | OFlags::WRONLY;
    let mut out = File::from(
        openat(target, ".", options, Mode::from_raw_mode(0o600))
            .map_err(|_| SaveError::Unavailable)?,
    );
    out.write_all(text.as_bytes())
        .and_then(|_| out.sync_all())
        .map_err(|_| SaveError::Unavailable)?;
    let meta = out.metadata().map_err(|_| SaveError::Unavailable)?;
    if !meta.is_file() || meta.nlink() != 0 || meta.mode() & 0o7777 != 0o600 {
        return Err(SaveError::Denied);
    }
    Ok(out)
}

fn reveal(file: File, folder: &File, name: &str) -> Result<(), SaveError> {
    use rustix::{
        fs::{AtFlags, CWD, linkat},
        io::Errno,
    };
    use std::os::fd::AsRawFd;
    let path = format!("/proc/self/fd/{}", file.as_raw_fd());
    linkat(CWD, path.as_str(), folder, name, AtFlags::SYMLINK_FOLLOW).map_err(|e| match e {
        Errno::EXIST => SaveError::Occupied,
        Errno::NOENT | Errno::OPNOTSUPP => SaveError::Unavailable,
        _ => SaveError::Unknown,
    })?;
    folder.sync_all().map_err(|_| SaveError::Unknown)
}

#[cfg(test)]
mod tests;
