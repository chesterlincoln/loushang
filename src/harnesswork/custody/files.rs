use super::*;
use rustix::fs::{AtFlags, FileType, Mode, OFlags, openat, statat};
use rustix::io::Errno;
use std::{
    fs::{Metadata, TryLockError},
    io::{Read, Write},
    os::unix::fs::MetadataExt,
};
const NAME: &str = "work.v1";
const FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::CLOEXEC)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);

type Id = (u64, u64);
fn id(m: &Metadata) -> Id {
    (m.dev(), m.ino())
}
fn check(f: &File, dir: bool) -> Result<Metadata, Error> {
    let m = f.metadata().map_err(|_| Error::Io)?;
    if m.uid() != rustix::process::getuid().as_raw()
        || m.mode() & 0o077 != 0
        || (if dir {
            !m.is_dir() || m.nlink() == 0
        } else {
            !m.is_file() || m.nlink() != 1
        })
    {
        return Err(Error::Denied);
    }
    Ok(m)
}
struct Guard(File);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}
fn lock(dir: &File, writing: bool) -> Result<Guard, Error> {
    check(dir, true)?;
    // 独立打开，避免调用方传入的 dup 误与原锁共享描述。
    let handle = File::from(
        openat(dir, ".", FLAGS | OFlags::DIRECTORY, Mode::empty()).map_err(|_| Error::Io)?,
    );
    let result = if writing {
        handle.try_lock()
    } else {
        handle.try_lock_shared()
    };
    result.map_err(|e| match e {
        TryLockError::WouldBlock => Error::Busy,
        _ => Error::Io,
    })?;
    check(&handle, true)?;
    Ok(Guard(handle))
}
fn exists(dir: &File) -> Result<bool, Error> {
    match statat(dir, NAME, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) if FileType::from_raw_mode(info.st_mode) == FileType::RegularFile => Ok(true),
        Ok(_) => Err(Error::Denied),
        Err(Errno::NOENT) => Ok(false),
        Err(_) => Err(Error::Io),
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Access {
    Reserve,
    Read,
    Resume,
}
fn file(dir: &File, mode: Access) -> Result<File, Error> {
    let flags = if mode == Access::Reserve {
        FLAGS | OFlags::CREATE | OFlags::EXCL | OFlags::APPEND | OFlags::RDWR
    } else if mode == Access::Resume {
        FLAGS | OFlags::APPEND | OFlags::RDWR
    } else {
        FLAGS
    };
    let f = File::from(openat(dir, NAME, flags, Mode::RUSR | Mode::WUSR).map_err(|_| Error::Io)?);
    let metadata = check(&f, false)?;
    // 创建时的描述符可读写，不能证明 umask 之后还能以相同权限重开。
    if mode == Access::Reserve && metadata.mode() & 0o600 != 0o600 {
        return Err(Error::Unconfirmed);
    }
    Ok(f)
}
pub(super) struct Roots {
    data: Guard,
    control: Guard,
}
impl Roots {
    pub fn acquire(data: &File, control: &File, mode: Access) -> Result<Self, Error> {
        if id(&check(data, true)?) == id(&check(control, true)?) {
            return Err(Error::Invalid);
        }
        let pair = Self {
            data: lock(data, mode != Access::Read)?,
            control: lock(control, mode != Access::Read)?,
        };
        let files = (exists(&pair.data.0)?, exists(&pair.control.0)?);
        match (mode == Access::Reserve, files) {
            (true, (false, false)) | (false, (true, true)) => Ok(pair),
            (true, _) => Err(Error::Occupied),
            (false, (false, false)) => Err(Error::Missing),
            _ => Err(Error::Incomplete),
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Stamp {
    node: Id,
    bytes: u64,
    ctime: (i64, i64),
    mtime: (i64, i64),
}
impl Stamp {
    fn new(f: &File) -> Result<Self, Error> {
        let m = check(f, false)?;
        Ok(Self {
            node: id(&m),
            bytes: m.len(),
            ctime: (m.ctime(), m.ctime_nsec()),
            mtime: (m.mtime(), m.mtime_nsec()),
        })
    }
}
pub(super) struct Pair {
    data: File,
    control: File,
    stamps: [Stamp; 2],
    roots: Roots,
}
impl Pair {
    pub fn open(roots: Roots, mode: Access) -> Result<Self, Error> {
        let control = file(&roots.control.0, mode)?;
        #[cfg(test)]
        if mode == Access::Reserve {
            fault(4)?;
        }
        let data = file(&roots.data.0, mode)?;
        let stamps = [Stamp::new(&data)?, Stamp::new(&control)?];
        let x = Self {
            data,
            control,
            stamps,
            roots,
        };
        x.stable()?;
        Ok(x)
    }
    pub fn binding(&self) -> Result<[Id; 4], Error> {
        Ok([
            id(&check(&self.roots.data.0, true)?),
            id(&check(&self.roots.control.0, true)?),
            self.stamps[0].node,
            self.stamps[1].node,
        ])
    }
    pub fn stable(&self) -> Result<(), Error> {
        for (dir, expected) in [
            (&self.roots.data.0, self.stamps[0]),
            (&self.roots.control.0, self.stamps[1]),
        ] {
            check(dir, true)?;
            if !exists(dir)? || Stamp::new(&file(dir, Access::Read)?)? != expected {
                return Err(Error::Incomplete);
            }
        }
        Ok(())
    }
    fn write(f: &mut File, stamp: &mut Stamp, new: &[u8]) -> Result<(), Error> {
        f.write_all(new)
            .and_then(|_| f.sync_all())
            .map_err(|_| Error::Io)?;
        let now = Stamp::new(f)?;
        if now.node != stamp.node || now.bytes != stamp.bytes + new.len() as u64 {
            return Err(Error::Incomplete);
        }
        *stamp = now;
        Ok(())
    }
    pub fn init(&mut self, header: &[u8]) -> Result<(), Error> {
        self.data.sync_all().map_err(|_| Error::Io)?;
        Self::write(&mut self.control, &mut self.stamps[1], header)?;
        self.roots
            .data
            .0
            .sync_all()
            .and_then(|_| self.roots.control.0.sync_all())
            .map_err(|_| Error::Io)?;
        self.stable()
    }
    pub fn append(&mut self, data: &[u8], ack: &[u8]) -> Result<(), Error> {
        self.stable()?;
        #[cfg(test)]
        fault(1)?;
        Self::write(&mut self.data, &mut self.stamps[0], data)?;
        #[cfg(test)]
        fault(2)?;
        Self::write(&mut self.control, &mut self.stamps[1], ack)?;
        self.stable()?;
        #[cfg(test)]
        fault(3)?;
        Ok(())
    }
    pub fn resync(&self) -> Result<(), Error> {
        self.stable()?;
        let sync = |f: &File, _stage: u8| -> Result<(), Error> {
            #[cfg(test)]
            fault(_stage)?;
            f.sync_all().map_err(|_| Error::Io)
        };
        sync(&self.data, 5)?;
        sync(&self.control, 6)?;
        sync(&self.roots.data.0, 7)?;
        sync(&self.roots.control.0, 8)?;
        self.stable()
    }
    pub fn read(&self) -> Result<(Vec<u8>, Vec<u8>), Error> {
        let bounded = |f: &File, limit: usize| -> Result<Vec<u8>, Error> {
            let length = check(f, false)?.len();
            if length > limit as u64 {
                return Err(Error::Capacity);
            }
            let mut buffer = Vec::with_capacity(length as usize + 1);
            f.take(limit as u64 + 1)
                .read_to_end(&mut buffer)
                .map_err(|_| Error::Io)?;
            if buffer.len() as u64 != length {
                return Err(Error::Incomplete);
            }
            Ok(buffer)
        };
        let control = bounded(&self.control, index::MAX_INDEX)?;
        let data = bounded(&self.data, rebuild::MAX_BYTES)?;
        self.stable()?;
        Ok((data, control))
    }
}
