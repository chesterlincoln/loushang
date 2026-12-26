//! Count the same raw names for discovery and both kinds of allocation.
//! Only allocation takes the directory lock. Existing writers remain independent.
use super::{Error, File, HeldLock, read_error};
use rustix::fs::{Dir, Mode, OFlags, openat};

const DIRECTORY_LIMIT: usize = 4096;

/// A read-only scan reserves no names. Callers with a nonzero requirement
/// must already hold the source lock.
fn visit(root: &File, needed: usize, mut inspect: impl FnMut(&[u8])) -> Result<(), Error> {
    let mut remaining = DIRECTORY_LIMIT.checked_sub(needed).ok_or(Error::Capacity)?;
    for item in Dir::read_from(root).map_err(read_error)? {
        let entry = item.map_err(read_error)?;
        let name = entry.file_name().to_bytes();
        if matches!(name, b"." | b"..") {
            continue;
        }
        remaining = remaining.checked_sub(1).ok_or(Error::Capacity)?;
        inspect(name);
    }
    Ok(())
}

pub(super) fn scan(root: &File, inspect: impl FnMut(&[u8])) -> Result<(), Error> {
    visit(root, 0, inspect)
}

/// Hold the returned descriptor through publication and final verification.
/// Cloning the pinned directory would share its flock across callers.
pub(super) fn reserve(
    root: &File,
    needed: usize,
    check: impl FnOnce(&File) -> Result<(), Error>,
) -> Result<HeldLock, Error> {
    let gate = File::from(
        openat(
            root,
            ".",
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(read_error)?,
    );
    let gate = HeldLock::acquire(gate)?;
    check(&gate.0)?;
    visit(&gate.0, needed, |_| {})?;
    Ok(gate)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(super) use tests::{Stage, pause};
