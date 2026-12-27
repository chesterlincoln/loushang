//! 目录描述符在持锁期间固定。目录由宿主独占，文件名仅用常量和库签发的修订。
use super::{Error, MAX_BYTES, ledger::MAX_INDEX};
use rustix::fs::{self, AtFlags, CWD, Dir, Mode, OFlags, ResolveFlags};
use std::{
    fs::{File, Permissions, TryLockError},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::{Component, Path},
};

pub(super) struct Disk {
    dir: File,
    uncertain: bool,
}

fn failure(error: impl Into<io::Error>) -> Error {
    match error.into().kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Error::Full,
        _ => Error::Unavailable,
    }
}

impl Disk {
    pub(super) fn lock(root: &Path) -> Result<Self, Error> {
        let dir = private_directory(root)?;
        dir.try_lock().map_err(|e| match e {
            TryLockError::WouldBlock => Error::Busy,
            TryLockError::Error(e) => failure(e),
        })?;
        let disk = Self {
            dir,
            uncertain: false,
        };
        // 先把上次失答时可见的目录项同步，再允许重开者读取终局。
        disk.dir.sync_all().map_err(|_| Error::Uncertain)?;
        Ok(disk)
    }

    pub(super) fn require_empty(&self) -> Result<(), Error> {
        for item in Dir::read_from(&self.dir).map_err(failure)? {
            if !matches!(item.map_err(failure)?.file_name().to_bytes(), b"." | b"..") {
                return Err(Error::Conflict);
            }
        }
        Ok(())
    }

    fn read(&self, name: &str, max: usize) -> Result<Vec<u8>, Error> {
        let mut bytes = Vec::new();
        let file = self.open(name, OFlags::RDONLY | OFlags::NONBLOCK, Mode::empty())?;
        let info = file.metadata().map_err(failure)?;
        if !info.is_file() || info.nlink() != 1 || info.mode() & 0o077 != 0 {
            return Err(Error::Damaged);
        }
        file.take(max as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(failure)?;
        if bytes.len() > max {
            return Err(Error::Damaged);
        }
        Ok(bytes)
    }

    fn open(&self, name: &str, flags: OFlags, mode: Mode) -> Result<File, Error> {
        let fd = fs::openat2(
            &self.dir,
            name,
            flags | OFlags::CLOEXEC,
            mode,
            ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
        )
        .map_err(failure)?;
        Ok(File::from(fd))
    }

    pub(super) fn index(&self) -> Result<Vec<u8>, Error> {
        if self.uncertain {
            return Err(Error::Uncertain);
        }
        self.read("index", MAX_INDEX)
    }

    pub(super) fn content(&self, revision: u64) -> Result<Vec<u8>, Error> {
        self.read(&format!("package-{revision}"), MAX_BYTES)
    }

    pub(super) fn stage(&mut self, next: u64, bytes: &[u8]) -> Result<(), Error> {
        self.publish(&format!("package-{next}"), bytes)
    }

    pub(super) fn commit(&mut self, index: &[u8]) -> Result<(), Error> {
        self.publish("index", index)
    }

    fn clear_pending(&self) -> Result<(), Error> {
        match fs::unlinkat(&self.dir, "pending", AtFlags::empty()) {
            Ok(()) | Err(rustix::io::Errno::NOENT) => Ok(()),
            Err(e) => Err(failure(e)),
        }
    }

    fn publish(&mut self, name: &str, data: &[u8]) -> Result<(), Error> {
        self.clear_pending()?;
        if let Err(e) = self.replace(name, data) {
            // 清理失败也至多留下一个固定暂存名，后续重试先清理。
            let _ = self.clear_pending();
            return Err(e);
        }
        self.uncertain = true;
        self.dir.sync_all().map_err(|_| Error::Uncertain)?;
        self.uncertain = false;
        Ok(())
    }

    fn create_pending(&self) -> Result<File, Error> {
        let f = self.open(
            "pending",
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL,
            Mode::RUSR | Mode::WUSR,
        )?;
        // umask 可能去掉属主读位。仅修正刚独占创建的文件，不改进程掩码。
        f.set_permissions(Permissions::from_mode(0o600))
            .map_err(failure)?;
        if f.metadata().map_err(failure)?.mode() & 0o7777 != 0o600 {
            return Err(Error::Unavailable);
        }
        Ok(f)
    }

    fn replace(&self, name: &str, data: &[u8]) -> Result<(), Error> {
        let mut f = self.create_pending()?;
        f.write_all(data).map_err(failure)?;
        f.sync_all().map_err(failure)?;
        // 写描述符仍可用并不代表能再次读取。改名前走与重开相同的受限读路径。
        if self.read("pending", data.len())? != data {
            return Err(Error::Damaged);
        }
        fs::renameat(&self.dir, "pending", &self.dir, name).map_err(failure)
    }
}

fn private_directory(root: &Path) -> Result<File, Error> {
    if !root.is_absolute() || root.components().any(|p| p == Component::ParentDir) {
        return Err(Error::Invalid);
    }
    let dir = File::from(
        fs::openat2(
            CWD,
            root,
            OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )
        .map_err(failure)?,
    );
    if dir.metadata().map_err(failure)?.mode() & 0o077 != 0 {
        return Err(Error::Invalid);
    }
    Ok(dir)
}

// 派生进程可能暂持相同的打开文件描述，主动释放避免影响立即重开。
impl Drop for Disk {
    fn drop(&mut self) {
        let _ = self.dir.unlock();
    }
}
