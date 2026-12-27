//! Linux 单机试验夹具。假定固定私有目录，只有本原型写入。内部文件形式不交付。
use super::{Error, MAX_BYTES, Receipt, digest};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

pub(super) struct Disk {
    root: PathBuf,
    lock: File,
}

fn io<T>(result: std::io::Result<T>) -> Result<T, Error> {
    result.map_err(|_| Error::Unavailable)
}

impl Disk {
    pub(super) fn lock(root: &Path) -> Result<Self, Error> {
        if !root.is_absolute() || !io(fs::symlink_metadata(root))?.is_dir() {
            return Err(Error::Invalid);
        }
        let lock = io(File::open(root))?;
        lock.try_lock().map_err(|e| match e {
            fs::TryLockError::WouldBlock => Error::Busy,
            fs::TryLockError::Error(_) => Error::Unavailable,
        })?;
        Ok(Self {
            root: root.into(),
            lock,
        })
    }

    pub(super) fn require_empty(&self) -> Result<(), Error> {
        if io(fs::read_dir(&self.root))?.next().is_some() {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn read(&self, name: &str, max: usize) -> Result<Vec<u8>, Error> {
        let flags = rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK;
        let f = io(OpenOptions::new()
            .read(true)
            .custom_flags(flags.bits() as i32)
            .open(self.root.join(name)))?;
        if !io(f.metadata())?.is_file() {
            return Err(Error::Unavailable);
        }
        let mut data = Vec::new();
        io(f.take(max as u64 + 1).read_to_end(&mut data))?;
        if data.len() > max {
            return Err(Error::Damaged);
        }
        Ok(data)
    }

    pub(super) fn load(&self, product: &str, workspace: &str) -> Result<Vec<Receipt>, Error> {
        io(self.lock.sync_all())?;
        let bytes = self.read("index", 262144)?;
        let (p, w, rows) = decode(&bytes)?;
        if p != product || w != workspace {
            return Err(Error::Scope);
        }
        Ok(rows)
    }

    pub(super) fn content(&self, revision: u64) -> Result<Vec<u8>, Error> {
        self.read(&format!("package-{revision}"), MAX_BYTES)
    }

    fn publish(&self, name: &str, data: &[u8]) -> Result<(), Error> {
        let temporary = self.root.join("pending");
        match fs::remove_file(&temporary) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(Error::Unavailable),
            _ => {}
        }
        let mut f = io(OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temporary))?;
        io(f.write_all(data))?;
        io(f.sync_all())?;
        io(fs::rename(temporary, self.root.join(name)))?;
        self.lock.sync_all().map_err(|_| Error::Uncertain)
    }

    pub(super) fn stage(&self, next: u64, bytes: &[u8]) -> Result<(), Error> {
        self.publish(&format!("package-{next}"), bytes)?;
        cut("staged");
        Ok(())
    }

    pub(super) fn save(
        &self,
        product: &str,
        workspace: &str,
        rows: &[Receipt],
    ) -> Result<(), Error> {
        let body =
            serde_json::to_vec(&(1, product, workspace, rows)).map_err(|_| Error::Unavailable)?;
        let mut bytes = digest(&body).into_bytes();
        bytes.extend_from_slice(&body);
        if bytes.len() > 262144 {
            return Err(Error::Full);
        }
        self.publish("index", &bytes)?;
        if !rows.is_empty() {
            cut("committed");
        }
        Ok(())
    }
}

fn decode(bytes: &[u8]) -> Result<(String, String, Vec<Receipt>), Error> {
    let (sum, body) = bytes.split_at_checked(64).ok_or(Error::Damaged)?;
    if digest(body).as_bytes() != sum {
        return Err(Error::Damaged);
    }
    let (version, p, w, rows): (u8, String, String, Vec<Receipt>) =
        serde_json::from_slice(body).map_err(|_| Error::Damaged)?;
    if version != 1 || rows.len() > 128 {
        return Err(Error::Damaged);
    }
    Ok((p, w, rows))
}

// 只用于独立进程的崩溃演练，控制量不进入公开接口或管理记录。
fn cut(point: &str) {
    if std::env::var("K03_FIXTURE_EXIT").as_deref() == Ok(point) {
        std::process::exit(86);
    }
}

// 其他线程同时派生进程时，子进程在 exec 前可能暂持同一打开文件描述。
impl Drop for Disk {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}
