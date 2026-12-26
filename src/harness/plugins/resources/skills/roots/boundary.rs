//! 只取得目录与标记元数据。不打开 gitdir 或旧目录内部。
use super::{Check, End, Error, Guard, Input, Layout, Marker, ResultOf};
use rustix::fs::{AtFlags, CWD, FileType, Mode, OFlags, ResolveFlags, openat2, statat};
use std::{fs::File, os::unix::fs::MetadataExt, path::Path};

#[derive(PartialEq, Eq)]
struct Stamp {
    kind: Marker,
    identity: (u64, u64),
    ctime: (i64, u32),
    size: i64,
}
#[derive(PartialEq, Eq)]
pub(super) struct Evidence {
    identity: (u64, u64),
    marker: Option<Stamp>,
}
pub(super) type Open<'a> = dyn Fn(&Path) -> std::io::Result<File> + 'a;
pub(super) fn open_dir(dir: &Path) -> std::io::Result<File> {
    Ok(File::from(openat2(
        CWD,
        dir,
        OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?))
}
fn marker(fd: &File, distance: u16) -> ResultOf<Option<Stamp>> {
    let Some(stat) = child(fd, ".git", distance)? else {
        return Ok(None);
    };
    let kind = match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => Marker::Directory,
        FileType::RegularFile if stat.st_nlink == 1 => Marker::File,
        _ => return Err(Error::UnsafeMarker(distance)),
    };
    Ok(Some(Stamp {
        kind,
        identity: (stat.st_dev, stat.st_ino),
        ctime: (stat.st_ctime, stat.st_ctime_nsec as u32),
        size: stat.st_size,
    }))
}
fn inspect(
    dir: &Path,
    distance: u16,
    git: bool,
    check: &mut Guard<'_>,
    open: &Open<'_>,
) -> ResultOf<(Evidence, File)> {
    check(Check::Inspect { dir, distance, git }).map_err(Error::Stopped)?;
    let fd = open(dir).map_err(|e| Error::Metadata(distance, e.kind()))?;
    let meta = fd
        .metadata()
        .map_err(|e| Error::Metadata(distance, e.kind()))?;
    let marker = if git { marker(&fd, distance)? } else { None };
    Ok((
        Evidence {
            identity: (meta.dev(), meta.ino()),
            marker,
        },
        fd,
    ))
}
fn child(fd: &File, name: &str, distance: u16) -> ResultOf<Option<rustix::fs::Stat>> {
    match statat(fd, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(info) => Ok(Some(info)),
        Err(rustix::io::Errno::NOENT) => Ok(None),
        Err(e) => Err(Error::Metadata(distance, std::io::Error::from(e).kind())),
    }
}
fn legacy(dir: &Path, distance: u16, fd: &File, check: &mut Guard<'_>) -> ResultOf<bool> {
    check(Check::Legacy { dir, distance }).map_err(Error::Stopped)?;
    Ok(child(fd, "skills", distance)?
        .is_some_and(|s| FileType::from_raw_mode(s.st_mode) == FileType::Directory))
}

impl Evidence {
    fn trust(&self, dir: &Path, check: &mut Guard<'_>) -> ResultOf<Option<Marker>> {
        let Some(stamp) = &self.marker else {
            return Ok(None);
        };
        check(Check::Trust {
            dir,
            marker: stamp.kind,
        })
        .map_err(Error::Stopped)?;
        Ok(Some(stamp.kind))
    }
}

impl Layout {
    pub(super) fn probe(
        input: Input<'_>,
        check: &mut Guard<'_>,
        open: &Open<'_>,
    ) -> ResultOf<Self> {
        let mut layout = Self {
            cwd: input.cwd.to_owned(),
            project: input.cwd.to_owned(),
            end: End::Cwd,
            observations: Vec::new(),
            sites: Vec::new(),
            migrations: Vec::new(),
        };
        // 绝对路径最多 4095 字节，单层至少占一个字节，距离可用 u16。
        for (i, dir) in input.cwd.ancestors().enumerate() {
            let git = Some(dir) != input.boundary;
            let (evidence, _) = inspect(dir, i as u16, git, check, open)?;
            let trusted = evidence.trust(dir, check)?;
            layout.observations.push(evidence);
            if !git || trusted.is_some() {
                layout.project = dir.to_owned();
                layout.end = trusted.map_or(End::Explicit, End::Git);
                break;
            }
        }
        Ok(layout)
    }

    fn recheck(
        &self,
        dir: &Path,
        i: usize,
        check: &mut Guard<'_>,
        open: &Open<'_>,
    ) -> ResultOf<File> {
        let git = self.end != End::Explicit || dir != self.project;
        let (evidence, fd) = inspect(dir, i as u16, git, check, open)?;
        if self.observations[i] != evidence {
            return Err(Error::Changed(i as u16));
        }
        Ok(fd)
    }

    pub(super) fn observe_legacy(
        &self,
        check: &mut Guard<'_>,
        open: &Open<'_>,
    ) -> ResultOf<Vec<u16>> {
        let mut migrations = vec![];
        for (i, dir) in self.cwd.ancestors().take(self.layers()).enumerate() {
            let fd = self.recheck(dir, i, check, open)?;
            if legacy(dir, i as u16, &fd, check)? {
                migrations.push(i as u16);
            }
        }
        Ok(migrations)
    }

    pub(super) fn verify(&self, check: &mut Guard<'_>, open: &Open<'_>) -> ResultOf<()> {
        // 无 Git 时仅 cwd 有项目根，但当时确认无标记的所有祖先都要复核。
        for (i, dir) in self
            .cwd
            .ancestors()
            .take(self.observations.len())
            .enumerate()
        {
            let fd = self.recheck(dir, i, check, open)?;
            self.observations[i].trust(dir, check)?;
            let distance = i as u16;
            if i < self.layers()
                && legacy(dir, distance, &fd, check)? != self.migrations.contains(&distance)
            {
                return Err(Error::Changed(distance));
            }
        }
        Ok(())
    }
}
