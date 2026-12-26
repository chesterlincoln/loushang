//! One independent open description per directory. Caller owns the ancestors.
use super::{Error, R};
use rustix::{
    fs::{AtFlags, FileType, Mode, OFlags, openat, statat},
    io::Errno,
};
use std::{
    fs::{File, Metadata, TryLockError},
    io::Write,
    os::unix::fs::{FileExt, MetadataExt},
};

const NAME: &str = "attempts.v1";
const SAFE: OFlags = OFlags::CLOEXEC
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
type Identity = [u64; 2];

fn identity(m: &Metadata) -> Identity {
    [m.dev(), m.ino()]
}
fn private(file: &File, directory: bool) -> R<Metadata> {
    let m = file.metadata()?;
    let kind = if directory {
        m.is_dir() && m.nlink() > 0
    } else {
        m.is_file() && m.nlink() == 1
    };
    if !kind || m.uid() != rustix::process::getuid().as_raw() || m.mode() & 0o077 != 0 {
        return Err(Error::Denied);
    }
    Ok(m)
}
struct Root(File);
impl Drop for Root {
    fn drop(&mut self) {
        // Passive descriptors inherited at fork must not prolong this lock.
        let _ = self.0.unlock();
    }
}
impl Root {
    fn lock(dir: &File, writing: bool) -> R<Self> {
        let f = File::from(
            openat(
                dir,
                ".",
                SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
                Mode::empty(),
            )
            .map_err(open_error)?,
        );
        let lock = if writing {
            f.try_lock()
        } else {
            f.try_lock_shared()
        };
        lock.map_err(|e| match e {
            TryLockError::WouldBlock => Error::Busy,
            _ => Error::Io,
        })?;
        let guard = Self(f);
        private(&guard.0, true)?;
        Ok(guard)
    }
    fn entry(&self) -> R<Option<Identity>> {
        match statat(&self.0, NAME, AtFlags::SYMLINK_NOFOLLOW) {
            Ok(m) if FileType::from_raw_mode(m.st_mode) == FileType::RegularFile => {
                Ok(Some([m.st_dev, m.st_ino]))
            }
            Ok(_) => Err(Error::Denied),
            Err(Errno::NOENT) => Ok(None),
            Err(e) => Err(open_error(e)),
        }
    }
}
fn open_error(e: Errno) -> Error {
    match e {
        Errno::ACCESS | Errno::PERM | Errno::LOOP => Error::Denied,
        _ => Error::Io,
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Stamp {
    id: Identity,
    mode: u32,
    size: u64,
    times: [i64; 4],
}
impl Stamp {
    fn read(file: &File) -> R<Self> {
        let m = private(file, false)?;
        Ok(Self {
            id: identity(&m),
            mode: m.mode(),
            size: m.len(),
            times: [m.ctime(), m.ctime_nsec(), m.mtime(), m.mtime_nsec()],
        })
    }
}
struct Slot {
    root: Root,
    file: File,
    stamp: Stamp,
}
impl Slot {
    fn open(root: Root, mode: Access) -> R<Self> {
        let flags = match mode {
            Access::Create => OFlags::CREATE | OFlags::EXCL | OFlags::APPEND | OFlags::RDWR,
            Access::Resume => OFlags::APPEND | OFlags::RDWR,
            Access::Inspect => OFlags::RDONLY,
        };
        let file = File::from(
            openat(&root.0, NAME, SAFE | flags, Mode::RUSR | Mode::WUSR).map_err(open_error)?,
        );
        let stamp = Stamp::read(&file)?;
        if matches!(mode, Access::Create) && stamp.size != 0 {
            return Err(Error::Corrupt);
        }
        // A newly created descriptor can allow I/O even if umask removed
        // the owner's read or write bit. Do not confirm an unusable pair.
        if mode != Access::Inspect && stamp.mode & 0o600 != 0o600 {
            return Err(Error::Denied);
        }
        let slot = Self { root, file, stamp };
        slot.check()?;
        Ok(slot)
    }
    fn check(&self) -> R<()> {
        private(&self.root.0, true)?;
        if self.root.entry()? != Some(self.stamp.id) || Stamp::read(&self.file)? != self.stamp {
            return Err(Error::Corrupt);
        }
        Ok(())
    }
    fn load(&self, limit: usize) -> R<Vec<u8>> {
        if self.stamp.size > limit as u64 {
            return Err(Error::Corrupt);
        }
        let mut bytes = vec![0; self.stamp.size as usize];
        self.file.read_exact_at(&mut bytes, 0)?;
        self.check()?;
        Ok(bytes)
    }
    fn extend(&mut self, bytes: &[u8]) -> R<()> {
        self.check()?;
        let before = self.stamp;
        self.file.write_all(bytes)?;
        self.file.sync_all()?;
        self.stamp = Stamp::read(&self.file)?;
        if self.stamp.id != before.id
            || self.stamp.mode != before.mode
            || self.stamp.size != before.size + bytes.len() as u64
        {
            return Err(Error::Corrupt);
        }
        let mut scratch = [0; 16 * 1024];
        let mut offset = before.size;
        for chunk in bytes.chunks(scratch.len()) {
            let buf = &mut scratch[..chunk.len()];
            self.file.read_exact_at(buf, offset)?;
            if buf != chunk {
                return Err(Error::Corrupt);
            }
            offset += chunk.len() as u64;
        }
        self.check()
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Access {
    Create,
    Resume,
    Inspect,
}
pub(super) struct Pair {
    data: Slot,
    control: Slot,
}
impl Pair {
    pub fn open(data: &File, control: &File, mode: Access) -> R<Self> {
        if identity(&private(data, true)?) == identity(&private(control, true)?) {
            return Err(Error::Invalid);
        }
        let data = Root::lock(data, mode != Access::Inspect)?;
        let control = Root::lock(control, mode != Access::Inspect)?;
        match (mode, data.entry()?, control.entry()?) {
            (Access::Create, None, None) => (),
            (Access::Create, _, _) => return Err(Error::Occupied),
            (_, None, None) => return Err(Error::Missing),
            (_, Some(_), Some(_)) => (),
            _ => return Err(Error::Corrupt),
        }
        let open = |root| {
            Slot::open(root, mode).map_err(|e| {
                if mode == Access::Create {
                    Error::Unconfirmed
                } else {
                    e
                }
            })
        };
        Ok(Self {
            data: open(data)?,
            control: open(control)?,
        })
    }
    pub fn objects(&self) -> R<[Identity; 4]> {
        Ok([
            identity(&private(&self.data.root.0, true)?),
            self.data.stamp.id,
            identity(&private(&self.control.root.0, true)?),
            self.control.stamp.id,
        ])
    }
    pub fn check(&self) -> R<()> {
        self.data.check()?;
        self.control.check()
    }
    pub fn load_control(&self, limit: usize) -> R<Vec<u8>> {
        self.control.load(limit)
    }
    pub fn load_data(&self, limit: usize) -> R<Vec<u8>> {
        self.data.load(limit)
    }
    pub fn establish(&mut self, initial: Option<&[u8]>) -> R<()> {
        self.data.file.sync_all()?;
        match initial {
            Some(header) => self.control.extend(header)?,
            None => self.control.file.sync_all()?,
        }
        self.data.root.0.sync_all()?;
        self.control.root.0.sync_all()?;
        self.check()
    }
    pub fn commit(&mut self, bytes: &[u8], frame: &[u8]) -> R<()> {
        self.data.extend(bytes)?;
        self.control.extend(frame)?;
        self.check()
    }
}
