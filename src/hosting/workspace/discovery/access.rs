use super::super::{identity, path_error, valid};
use super::{Cancellation, Discovery, Error, File, Found, active};
use rustix::{
    fs::{Mode, OFlags, ResolveFlags, openat2},
    io::Errno,
};
use std::{
    fs::Metadata,
    io::{ErrorKind, Read},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
};

#[derive(PartialEq, Eq)]
pub(super) struct Stamp {
    device: u64,
    inode: u64,
    mode: u32,
    links: u64,
    length: u64,
    changed: (i64, i64),
}

impl From<&Metadata> for Stamp {
    fn from(m: &Metadata) -> Self {
        Self {
            device: m.dev(),
            inode: m.ino(),
            mode: m.mode(),
            links: m.nlink(),
            length: m.len(),
            changed: (m.ctime(), m.ctime_nsec()),
        }
    }
}
impl Stamp {
    fn check(&self, file: &File) -> Result<(), Error> {
        if *self != Self::from(&metadata(file)?) {
            return Err(Error::Conflict);
        }
        Ok(())
    }
}

pub(super) fn allowed(p: &str) -> bool {
    valid(p)
        && !p
            .split('/')
            .any(|s| s.eq_ignore_ascii_case("target") || s.eq_ignore_ascii_case("node_modules"))
}

// O_PATH keeps devices inert. NOFOLLOW may return the final link itself:
// callers require a directory or a verified single-link regular file.
pub(super) fn beneath(dir: &File, p: &str) -> Result<File, Error> {
    openat2(
        dir,
        p,
        OFlags::PATH | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )
    .map(File::from)
    .map_err(|e| match e {
        Errno::NOSYS | Errno::INVAL | Errno::NOTSUP => Error::Io,
        Errno::AGAIN => Error::Conflict,
        _ => path_error(e),
    })
}
pub(super) fn metadata(file: &File) -> Result<Metadata, Error> {
    file.metadata().map_err(|_| Error::Io)
}
pub(super) fn unchanged(a: &File, b: &File) -> Result<(), Error> {
    if identity(a)? != identity(b)? {
        return Err(Error::Conflict);
    }
    Ok(())
}
impl Discovery {
    pub(super) fn content(&self, found: &Found, cancel: &Cancellation) -> Result<Vec<u8>, Error> {
        active(cancel)?;
        self.verify()?;
        let pinned = beneath(&self.root, &found.path)?;
        found.version.check(&pinned)?;
        // Trusted procfs reopens this live descriptor rather than following
        // a possibly replaced directory entry. Never fall back to the name.
        let file =
            File::open(format!("/proc/self/fd/{}", pinned.as_raw_fd())).map_err(|e| {
                match e.kind() {
                    ErrorKind::PermissionDenied => Error::Denied,
                    _ => Error::Io,
                }
            })?;
        found.version.check(&file)?;
        active(cancel)?;
        // The caller already charged this length. Do not probe past it.
        let len = found.version.length;
        let mut buf = Vec::with_capacity(len as usize);
        (&file)
            .take(len)
            .read_to_end(&mut buf)
            .map_err(|_| Error::Io)?;
        #[cfg(test)]
        super::tests::after_read();
        active(cancel)?;
        if buf.len() as u64 != len {
            return Err(Error::Conflict);
        }
        found.version.check(&file)?;
        found.version.check(&beneath(&self.root, &found.path)?)?;
        self.verify()?;
        active(cancel)?;
        Ok(buf)
    }
}
