//! One private fixture. The host directory is the independent registry and lock.
use super::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, TryLockError},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
    time::SystemTime,
};

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Identity(u64, u64, SystemTime);

pub(super) fn identity(file: &File, directory: bool) -> Result<Identity, Error> {
    let m = file.metadata().map_err(io)?;
    let private = m.uid() == rustix::process::getuid().as_raw() && m.mode() & 0o077 == 0;
    let kind = if directory {
        m.is_dir()
    } else {
        m.is_file() && m.nlink() == 1
    };
    if !private || !kind {
        return Err(Error::Denied);
    }
    Ok(Identity(m.dev(), m.ino(), m.created().map_err(io)?))
}

fn io(_: std::io::Error) -> Error {
    Error::Io
}

fn open(path: &Path) -> Result<File, Error> {
    use rustix::fs::OFlags;
    File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32)
        .open(path)
        .map_err(io)
}

pub(super) struct Root {
    path: PathBuf,
    lease: File,
    _single_writer: std::cell::Cell<()>,
}

// A concurrently spawned child can briefly inherit a descriptor until exec.
impl Drop for Root {
    fn drop(&mut self) {
        let _ = self.lease.unlock();
    }
}

impl Root {
    pub fn lock(root: &Path) -> Result<Self, Error> {
        if !root.is_absolute() || root.canonicalize().map_err(io)? != root {
            return Err(Error::Denied);
        }
        let lease = open(root)?;
        identity(&lease, true)?;
        lease.try_lock().map_err(|e| match e {
            TryLockError::WouldBlock => Error::Busy,
            TryLockError::Error(_) => Error::Io,
        })?;
        Ok(Self {
            path: root.into(),
            lease,
            _single_writer: std::cell::Cell::new(()),
        })
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }

    fn file(&self, name: &str) -> Result<File, Error> {
        let path = self.path(name);
        if path.canonicalize().map_err(io)? != path {
            return Err(Error::Stale);
        }
        open(&path)
    }

    pub fn claim(&self) -> Result<Identity, Error> {
        self.object("depot/claim", false)
    }

    fn object(&self, name: &str, directory: bool) -> Result<Identity, Error> {
        identity(&self.file(name)?, directory)
    }

    pub fn origins(&self) -> Result<[Identity; 6], Error> {
        Ok([
            self.object("", true)?,
            self.object("project", true)?,
            self.object("sessions", true)?,
            self.object("sessions/box.lock", false)?,
            self.object("depot", true)?,
            self.object("owner", false)?,
        ])
    }

    pub fn load<T: DeserializeOwned>(&self, name: &str) -> Result<T, Error> {
        let file = self.file(name)?;
        identity(&file, false)?;
        let mut data = vec![];
        file.take(8193).read_to_end(&mut data).map_err(io)?;
        if data.len() > 8192 {
            return Err(Error::Capacity);
        }
        serde_json::from_slice(&data).map_err(|_| Error::Corrupt)
    }

    pub fn save(&self, name: &str, value: &impl Serialize) -> Result<(), Error> {
        let path = self.path(name);
        let parent = path.parent().ok_or(Error::Invalid)?;
        let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(io)?;
        let data = serde_json::to_vec(value).map_err(|_| Error::Invalid)?;
        if data.len() > 8192 {
            return Err(Error::Capacity);
        }
        temp.write_all(&data).map_err(io)?;
        temp.as_file().sync_all().map_err(io)?;
        temp.persist(&path).map_err(|_| Error::Io)?;
        File::open(parent).and_then(|f| f.sync_all()).map_err(io)
    }

    pub fn sessions(&self) -> Result<SessionDirectory, Error> {
        match fs::symlink_metadata(self.path("sessions/box.inputs")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(_) => return Err(Error::Io),
            Ok(_) => return Err(Error::Stale),
        }
        SessionDirectory::scan(&self.path("sessions"))
    }
}
