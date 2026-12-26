//! Keep descriptors alive to disambiguate inode reuse. Always compare the
//! current names with the held objects, not just the original inode numbers.
use super::{Digest, Error, File, LIMIT, MetadataExt, Read, Sha256, Storage, options, safe};

pub(super) struct Published {
    file: File,
    digest: [u8; 32],
}

impl Published {
    pub(super) fn selected(file: File, digest: [u8; 32]) -> Result<Self, Error> {
        if !matches_digest(&file, digest)? {
            return Err(Error::Stale);
        }
        Ok(Self { file, digest })
    }

    pub(super) fn new(file: File, bytes: &[u8]) -> Self {
        Self {
            file,
            digest: Sha256::digest(bytes).into(),
        }
    }
}

// Always called on a newly opened file description, at offset zero.
fn matches_digest(file: &File, expected: [u8; 32]) -> Result<bool, Error> {
    let mut digest = Sha256::new();
    let bytes =
        std::io::copy(&mut file.take(LIMIT as u64 + 1), &mut digest).map_err(|_| Error::Io)?;
    Ok(bytes <= LIMIT as u64 && <[u8; 32]>::from(digest.finalize()) == expected)
}

fn same(current: &File, pinned: &File, dir: bool) -> Result<(), Error> {
    safe(current, dir).map_err(|_| Error::Io)?;
    let identity = |file: &File| {
        file.metadata()
            .map(|m| (m.dev(), m.ino()))
            .map_err(|_| Error::Io)
    };
    if identity(current)? != identity(pinned)? {
        return Err(Error::Io);
    }
    Ok(())
}

impl Storage {
    // The marker is empty only during initialization or recovery of a
    // newly published log whose creator did not finish marking it.
    pub(super) fn check_marker(&self) -> Result<bool, Error> {
        let root = options().open(&self.root).map_err(|_| Error::Io)?;
        same(&root, &self.dir, true)?;
        let lock = options()
            .open(self.path.with_extension("lock"))
            .map_err(|_| Error::Io)?;
        same(&lock, &self.lock.0, false)?;
        let mut bytes = Vec::new();
        lock.take(2)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Io)?;
        match bytes.as_slice() {
            b"" => Ok(false),
            b"1" => Ok(true),
            _ => Err(Error::Corrupt),
        }
    }

    pub(super) fn verify_published(&self, expected: &Published) -> Result<(), Error> {
        if !self.check_marker().map_err(|_| Error::Io)? {
            return Err(Error::Io);
        }
        let file = options().open(&self.path).map_err(|_| Error::Io)?;
        same(&file, &expected.file, false)?;
        if !matches_digest(&file, expected.digest)? {
            return Err(Error::Io);
        }
        Ok(())
    }

    pub(in crate::harness) fn verify(&self) -> Result<(), Error> {
        match &self.published {
            Some(published) => self.verify_published(published),
            None if !self.check_marker().map_err(|_| Error::Io)?
                && matches!(std::fs::symlink_metadata(&self.path),Err(e) if e.kind()==std::io::ErrorKind::NotFound) =>
            {
                Ok(())
            }
            None => Err(Error::Io),
        }
    }
}

/// Keep both objects alive without retaining the lock's open file description.
pub(in crate::harness) struct Origin {
    directory: File,
    marker: File,
}
impl Storage {
    pub(in crate::harness) fn origin(&self) -> Result<Origin, Error> {
        let directory = self.dir.try_clone().map_err(|_| Error::Io)?;
        let marker = options()
            .open(self.path.with_extension("lock"))
            .map_err(|_| Error::Io)?;
        same(&marker, &self.lock.0, false)?;
        Ok(Origin { directory, marker })
    }
    pub(in crate::harness) fn matches_origin(&self, origin: &Origin) -> Result<(), Error> {
        same(&self.dir, &origin.directory, true)
            .and_then(|_| same(&self.lock.0, &origin.marker, false))
            .map_err(|_| Error::Stale)
    }
}
