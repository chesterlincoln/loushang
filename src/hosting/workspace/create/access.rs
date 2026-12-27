//! Parent-chain checks and observation on retained objects.
use super::*;
use rustix::{
    fs::{ResolveFlags, openat2},
    io::Errno,
};
use std::os::unix::fs::FileExt;

pub(super) fn metadata(f: &File) -> R<Metadata> {
    super::super::attributes(f).map_err(Into::into)
}
pub(super) fn stamp(m: &Metadata) -> [u64; 6] {
    [
        m.dev(),
        m.ino(),
        m.mode().into(),
        m.ctime() as u64,
        m.ctime_nsec() as u64,
        m.len(),
    ]
}
// O_PATH with NOFOLLOW can return a symlink descriptor. Any directory
// entry, including a dangling symlink, is occupied. Never open it for data.
pub(super) fn entry(dir: &File, name: &str) -> R<Option<File>> {
    match openat(dir, name, SAFE | OFlags::PATH, Mode::empty()) {
        Ok(fd) => Ok(Some(fd.into())),
        Err(Errno::NOENT) => Ok(None),
        Err(e) => Err(path_error(e).into()),
    }
}
pub(super) struct Location {
    pub(super) parent: File,
    pub(super) objects: [u8; 32],
    pub(super) state: [u8; 32],
}
pub(super) fn location(w: &Workspace, name: &str, c: &Cancellation) -> R<Location> {
    let mut parent = w.current_root()?;
    let mut objects = Sha256::new();
    let mut state = Sha256::new();
    let mut include = |m: Metadata| {
        objects.update(m.dev().to_be_bytes());
        objects.update(m.ino().to_be_bytes());
        for n in stamp(&m) {
            state.update(n.to_be_bytes())
        }
    };
    active(c)?;
    include(w.root_attributes(&parent)?);
    let mut parts = name.split('/');
    parts.next_back();
    for part in parts {
        active(c)?;
        parent = project_child(&parent, part)?;
        include(metadata(&parent)?);
    }
    Ok(Location {
        parent,
        objects: objects.finalize().into(),
        state: state.finalize().into(),
    })
}
fn project_child(parent: &File, name: &str) -> R<File> {
    let child = descend(parent, name)?;
    if entry(&child, ".git")?.is_some() {
        return Err(LocalError::Denied.into());
    }
    Ok(child)
}
pub(super) fn descend(parent: &File, p: &str) -> R<File> {
    Ok(openat2(
        parent,
        p,
        SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )
    .map_err(|e| match e {
        Errno::NOSYS | Errno::INVAL | Errno::NOTSUP => LocalError::Io,
        Errno::AGAIN => LocalError::Conflict,
        _ => path_error(e),
    })?
    .into())
}
pub(super) struct Mark {
    pub(super) file: File,
    pub(super) state: [u64; 6],
    pub(super) digest: [u8; 32],
}
impl Mark {
    pub(super) fn matches(&self, workspace: &Workspace, f: &File) -> R<bool> {
        let matches = self.matches_file(f)?;
        workspace.guard()?;
        Ok(matches)
    }

    fn matches_file(&self, f: &File) -> R<bool> {
        let now = metadata(f)?;
        if now.nlink() != 1 || stamp(&now) != self.state {
            return Ok(false);
        }
        // The approved length was bounded at admission. Read only our retained
        // object, never the foreign name (including after a replacement).
        let mut buf = vec![0; now.len() as usize];
        self.file
            .read_exact_at(&mut buf, 0)
            .map_err(|_| LocalError::Io)?;
        #[cfg(test)]
        tests::checkpoint(tests::Step::ReadBack);
        let end = metadata(&self.file)?;
        Ok(end.nlink() == 1
            && stamp(&end) == self.state
            && <[u8; 32]>::from(Sha256::digest(buf)) == self.digest)
    }
}
