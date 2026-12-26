use super::{Candidate, Error, MAX_BYTES, Source};
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs::{File, Metadata},
    io::Read,
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path},
};

/// 一次显式发现保留的目录描述符和候选名。内容在选中后读取。
pub struct Directory {
    root: File,
    key: String,
    names: Vec<String>,
}

impl Directory {
    /// 只遍历受信宿主选取的专用本地目录一层。要求绝对路径，禁止链接和父级回退。
    /// 需要 Linux openat2。最多 256 个非点项，枚举异常时拒绝整次发现。
    pub fn open(path: &Path) -> Result<Self, Error> {
        if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
            return Err(Error::Path);
        }
        let root = File::from(openat2(
            CWD,
            path,
            OFlags::DIRECTORY | OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
            ResolveFlags::NO_SYMLINKS,
        )?);
        let info = root.metadata()?;
        let key = format!(
            "{:x}",
            Sha256::new()
                .chain_update(path.as_os_str().as_bytes())
                .chain_update(info.dev().to_le_bytes())
                .chain_update(info.ino().to_le_bytes())
                .finalize()
        );
        let entries = Dir::read_from(&root)?.map(|item| Ok(item?.file_name().to_bytes().to_vec()));
        Ok(Self {
            root,
            key,
            names: collect_names(entries)?,
        })
    }

    /// 返回排序后的 .json 单名。此时尚未检查文件类型及内容。
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// 只读已列出的单名。禁止子项跨挂载、跟随链接或使用多重硬链接。
    /// 依赖正常的 procfs。检查前替换文件可能读到新版本，请按返回的实际修订核对。
    pub fn inspect(&self, name: &str) -> Result<Candidate, Error> {
        let (source, bytes) = self.read_selected(name)?;
        Candidate::parse(source, &bytes)
    }

    pub(in crate::harness::plugins) fn read_selected(
        &self,
        name: &str,
    ) -> Result<(Source, Vec<u8>), Error> {
        if !self.names.iter().any(|n| n == name) {
            return Err(Error::NotListed);
        }
        let node = pin(&self.root, name)?;
        let before = node.metadata()?;
        if !before.is_file() || before.nlink() != 1 {
            return Err(Error::UnsafeFile);
        }
        if before.len() > MAX_BYTES as u64 {
            return Err(Error::Bytes);
        }
        // 只重开已核对的普通文件，不按可能已被换掉的目录项开第二次。
        let file = File::open(format!("/proc/self/fd/{}", node.as_raw_fd()))?;
        let bytes = read_snapshot(&file, &before)?;
        let source = Source::Local {
            directory: self.key.clone(),
            name: name.into(),
        };
        Ok((source, bytes))
    }
}

fn collect_names(
    entries: impl Iterator<Item = Result<Vec<u8>, Error>>,
) -> Result<Vec<String>, Error> {
    let mut seen = BTreeSet::new();
    for entry in entries {
        let bytes = entry?;
        if matches!(bytes.as_slice(), b"." | b"..") {
            continue;
        }
        if !seen.insert(bytes) {
            return Err(Error::Changed);
        }
        if seen.len() > 256 {
            return Err(Error::DirectoryLimit);
        }
    }
    let mut names = Vec::new();
    for bytes in seen {
        if let Some(stem) = bytes.strip_suffix(b".json") {
            if !(1..=64).contains(&stem.len())
                || !stem
                    .iter()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
            {
                return Err(Error::Path);
            }
            names.push(String::from_utf8(bytes).map_err(|_| Error::Path)?);
        }
    }
    Ok(names)
}

fn pin(root: &File, name: &str) -> Result<File, Error> {
    // O_PATH 允许先查类型，避免打开 FIFO 或设备。
    Ok(File::from(openat2(
        root,
        name,
        OFlags::PATH | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?))
}

fn read_snapshot(file: &File, before: &Metadata) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(Error::Bytes);
    }
    let stamp = |m: &Metadata| {
        (
            m.dev(),
            m.ino(),
            m.nlink(),
            m.len(),
            m.ctime(),
            m.ctime_nsec(),
            m.mtime(),
            m.mtime_nsec(),
        )
    };
    if bytes.len() as u64 != before.len() || stamp(before) != stamp(&file.metadata()?) {
        return Err(Error::Changed);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn interrupted_or_duplicate_listing_discards_all_names() {
        let good = Ok(b"one.json".to_vec());
        let failure = Error::Io(ErrorKind::PermissionDenied);
        assert_eq!(
            collect_names([good.clone(), Err(failure.clone())].into_iter()),
            Err(failure)
        );
        for name in [b"two.json".as_slice(), b"unrelated", b"\xff"] {
            let other = Ok(name.to_vec());
            assert_eq!(
                collect_names([good.clone(), other.clone(), other].into_iter()),
                Err(Error::Changed)
            );
        }
    }

    #[test]
    fn size_change_between_open_and_completion_is_rejected() {
        let temp = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(temp.path(), b"initial").unwrap();
        let file = File::open(temp.path()).unwrap();
        let before = file.metadata().unwrap();
        std::fs::write(temp.path(), b"changed length").unwrap();
        assert_eq!(read_snapshot(&file, &before), Err(Error::Changed));
    }

    #[test]
    fn cross_mount_is_rejected_by_kernel_before_type_check() {
        let root = File::open("/").unwrap();
        assert_eq!(
            pin(&root, "proc").err(),
            Some(Error::Io(ErrorKind::CrossesDevices))
        );
    }
}
