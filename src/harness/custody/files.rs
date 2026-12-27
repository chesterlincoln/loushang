//! The host serializes naming and authorization. Neither checksum authenticates a host.
//! Use two pinned private directories. A rename is not a durability acknowledgement.
use super::{Error, Site};
use crate::harness::storage;
use rustix::fs::{CWD, Mode, OFlags, ResolveFlags, openat2};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, TryLockError},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, PermissionsExt},
    },
    path::{Component, Path, PathBuf},
    time::SystemTime,
};
const LIMIT: u64 = 65536;

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
pub(super) struct Identity(u64, u64, SystemTime);

pub(super) fn identity(file: &File) -> Result<Identity, Error> {
    let m = file.metadata().map_err(io)?;
    Ok(Identity(m.dev(), m.ino(), m.created().map_err(io)?))
}

fn io(_: std::io::Error) -> Error {
    Error::Io
}

fn resolve(path: &Path) -> Result<File, Error> {
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(Error::Denied);
    }
    let file = File::from(
        openat2(
            CWD,
            path,
            OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )
        .map_err(storage::read_error)?,
    );
    Ok(file)
}

pub(super) fn open(path: &Path, dir: bool) -> Result<File, Error> {
    let file = resolve(path)?;
    storage::safe(&file, dir)?;
    Ok(file)
}

impl Site {
    pub(super) fn validate(&self) -> Result<(), Error> {
        let roots = [&self.project, &self.sessions, &self.registry, &self.depot];
        for (i, a) in roots.iter().enumerate() {
            if roots
                .iter()
                .skip(i + 1)
                .any(|b| a.starts_with(b) || b.starts_with(a))
            {
                return Err(Error::Denied);
            }
        }
        if self.owner.starts_with(&self.project) || self.owner.starts_with(&self.sessions) {
            return Err(Error::Denied);
        }
        Ok(())
    }

    fn project_id(&self) -> Result<Identity, Error> {
        let project = resolve(&self.project)?;
        if !project.metadata().map_err(io)?.is_dir() {
            return Err(Error::Denied);
        }
        identity(&project)
    }

    pub(super) fn origins(&self, id: &str) -> Result<Vec<Identity>, Error> {
        let mut result = vec![self.project_id()?];
        for path in [&self.sessions, &self.registry, &self.depot] {
            result.push(identity(&open(path, true)?)?);
        }
        result.push(self.owner_id()?);
        result.push(identity(&self.marker(id)?)?);
        Ok(result)
    }
    pub(super) fn owner_id(&self) -> Result<Identity, Error> {
        identity(&open(&self.owner, false)?)
    }
    pub(super) fn marker(&self, id: &str) -> Result<File, Error> {
        open(&self.sessions.join(format!("{id}.lock")), false)
    }
}

pub(super) fn lock(file: &File) -> Result<(), Error> {
    file.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => Error::Busy,
        TryLockError::Error(_) => Error::Io,
    })
}

pub(super) fn digest(data: impl Serialize) -> Result<[u8; 32], Error> {
    let mut hash = Sha256::new();
    serde_json::to_writer(&mut hash, &data).map_err(|_| Error::Io)?;
    Ok(hash.finalize().into())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document<T> {
    format: u8,
    object: Identity,
    payload: T,
    digest: [u8; 32],
}

impl<T: Serialize> Document<T> {
    fn check(self, file: &File) -> Result<(T, [u8; 32]), Error> {
        if self.format != 1 {
            return Err(Error::Version);
        }
        if identity(file)? != self.object {
            return Err(Error::Stale);
        }
        if digest((&self.object, &self.payload))? != self.digest {
            return Err(Error::Corrupt);
        }
        Ok((self.payload, self.digest))
    }
}

pub(super) struct Journal {
    root: File,
    path: PathBuf,
}

impl Drop for Journal {
    fn drop(&mut self) {
        let _ = self.root.unlock();
    }
}

impl Journal {
    pub(super) fn acquire(path: &Path, name: &str) -> Result<Self, Error> {
        let root = open(path, true)?;
        lock(&root)?;
        let path = PathBuf::from(format!("/proc/self/fd/{}/{name}", root.as_raw_fd()));
        Ok(Self { root, path })
    }

    pub(super) fn vacant(&self) -> Result<(), Error> {
        match self.path.symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Ok(_) => Err(Error::Conflict),
            Err(_) => Err(Error::Io),
        }
    }

    fn sync(&self) -> Result<(), Error> {
        #[cfg(test)]
        if super::tests::fault(self.path.file_name().and_then(|x| x.to_str())) {
            return Err(Error::Io);
        }
        self.root.sync_all().map_err(io)
    }

    // Reconfirm the directory even on a subsequent read. In particular a
    // visible receipt from an interrupted rename cannot release a duty by itself.
    pub(super) fn read<T: DeserializeOwned + Serialize>(&self) -> Result<(T, [u8; 32]), Error> {
        let file = storage::options().open(&self.path).map_err(io)?;
        storage::safe(&file, false)?;
        let mut bytes = vec![];
        (&file)
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(io)?;
        if bytes.len() as u64 > LIMIT {
            return Err(Error::Capacity);
        }
        let doc: Document<T> = serde_json::from_slice(&bytes).map_err(|_| Error::Corrupt)?;
        let value = doc.check(&file)?;
        self.sync()?;
        Ok(value)
    }

    fn private_temp(&self) -> Result<tempfile::NamedTempFile, Error> {
        let dir = self.path.parent().ok_or(Error::Io)?;
        let temp = tempfile::NamedTempFile::new_in(dir).map_err(io)?;
        // A restrictive umask can remove owner read access even on a writable fd.
        let file = temp.as_file();
        file.set_permissions(std::fs::Permissions::from_mode(0o600))
            .map_err(io)?;
        storage::safe(file, false)?;
        if file.metadata().map_err(io)?.mode() & 0o7777 != 0o600 {
            return Err(Error::Denied);
        }
        Ok(temp)
    }

    pub(super) fn save(&self, payload: &impl Serialize, fresh: bool) -> Result<[u8; 32], Error> {
        let mut temp = self.private_temp()?;
        let object = identity(temp.as_file())?;
        let digest = digest((&object, payload))?;
        let bytes = serde_json::to_vec(&Document {
            format: 1,
            object,
            payload,
            digest,
        })
        .map_err(|_| Error::Io)?;
        if bytes.len() as u64 > LIMIT {
            return Err(Error::Capacity);
        }
        temp.write_all(&bytes)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(io)?;
        self.publish(temp, fresh)?;
        Ok(digest)
    }

    fn publish(&self, temp: tempfile::NamedTempFile, fresh: bool) -> Result<(), Error> {
        if fresh {
            temp.persist_noclobber(&self.path).map_err(|_| Error::Io)?;
        } else {
            temp.persist(&self.path).map_err(|_| Error::Io)?;
        }
        self.sync()
    }
}
