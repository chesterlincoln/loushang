//! One bounded sample. No repository configuration, object alternates or subprocesses.
mod format;
use super::*;
use InspectError::{Invalid, Unsupported};
use flate2::{Decompress, FlushDecompress, Status as StreamStatus};
use format::{commit_tree, index_entries, object_id, resolve_head, tree_entry};
use rustix::io::Errno;

const FILE: usize = 1024 * 1024;
const BUDGET: usize = 16 * FILE;
type R<T> = Result<T, InspectError>;

fn dir(parent: &File, path: &str) -> R<File> {
    openat(
        parent,
        path,
        SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|e| path_error(e).into())
}

struct Source<'a> {
    root: File,
    remaining: usize,
    cancel: &'a Cancellation,
}
impl Source<'_> {
    fn charge(&mut self, count: usize) -> R<()> {
        check(self.cancel)?;
        self.remaining = self.remaining.checked_sub(count).ok_or(Error::Limit)?;
        Ok(())
    }
    fn read(&mut self, path: &str) -> R<Vec<u8>> {
        check(self.cancel)?;
        if path.len() > 512
            || path
                .split('/')
                .any(|p| p.is_empty() || p == "." || p == "..")
        {
            return Err(Invalid);
        }
        let mut d = self.root.try_clone().map_err(|_| Error::Io)?;
        let mut parts = path.split('/');
        let name = parts.next_back().ok_or(Invalid)?;
        for part in parts {
            d = dir(&d, part)?;
        }
        let f: File = openat(&d, name, SAFE | OFlags::RDONLY, Mode::empty())
            .map_err(path_error)?
            .into();
        self.stable_file(&f, || {})
    }
    fn stable_file(&mut self, f: &File, before_read: impl FnOnce()) -> R<Vec<u8>> {
        let m = f.metadata().map_err(|_| Error::Io)?;
        if !m.is_file() || m.nlink() != 1 {
            return Err(Error::Denied.into());
        }
        before_read();
        let raw = self.read_exact_size(f, m.len())?;
        let after = f.metadata().map_err(|_| Error::Io)?;
        if stamp(&m) != stamp(&after) || after.len() != m.len() || after.nlink() != 1 {
            return Err(InspectError::Changed);
        }
        Ok(raw)
    }
    fn read_exact_size(&mut self, mut file: &File, size: u64) -> R<Vec<u8>> {
        if size > FILE as u64 {
            return Err(Error::Limit.into());
        }
        // Reserve the entire payload before reading. Even growth cannot
        // induce a one-byte probe outside the budget. Recheck metadata later.
        self.charge(size as usize)?;
        let mut raw = vec![0; size as usize];
        file.read_exact(&mut raw).map_err(|e| match e.kind() {
            std::io::ErrorKind::UnexpectedEof => InspectError::Changed,
            _ => Error::Io.into(),
        })?;
        Ok(raw)
    }
    fn inflate(&mut self, raw: &[u8]) -> R<Vec<u8>> {
        check(self.cancel)?;
        let capacity = FILE.min(self.remaining);
        if capacity == 0 {
            return Err(Error::Limit.into());
        }
        let mut data = vec![0; capacity];
        let mut z = Decompress::new(true);
        let result = z.decompress(raw, &mut data, FlushDecompress::Finish);
        let n = z.total_out() as usize;
        self.charge(n)?;
        match result {
            Ok(StreamStatus::StreamEnd) if z.total_in() == raw.len() as u64 => {}
            Ok(StreamStatus::Ok | StreamStatus::BufError) if n == capacity => {
                return Err(Error::Limit.into());
            }
            _ => return Err(Invalid),
        }
        data.truncate(n);
        Ok(data)
    }
    fn object(&mut self, oid: &str, kind: &str) -> R<Vec<u8>> {
        if !object_id(oid) {
            return Err(Invalid);
        }
        let raw = self.read(&format!("objects/{}/{}", &oid[..2], &oid[2..]))?;
        let data = self.inflate(&raw)?;
        if format!("{:x}", Sha1::digest(&data)) != oid {
            return Err(Invalid);
        }
        let zero = data.iter().position(|b| *b == 0).ok_or(Invalid)?;
        let (header, body) = data.split_at(zero);
        if header != format!("{kind} {}", body.len() - 1).as_bytes() {
            return Err(Invalid);
        }
        Ok(body[1..].to_vec())
    }
}
pub(super) struct Reader<'a> {
    pub(super) dir: File,
    pub(super) commit: String,
    pub(super) head: [u8; 32],
    pub(super) index: [u8; 32],
    pub(super) staged: BTreeMap<Vec<u8>, Blob>,
    tree: String,
    source: Source<'a>,
    trees: BTreeMap<String, Vec<u8>>,
}
impl<'a> Reader<'a> {
    fn check_index(dir: &File) -> R<()> {
        match openat(dir, "index.lock", SAFE | OFlags::PATH, Mode::empty()) {
            Err(Errno::NOENT) => {}
            Ok(_) => return Err(InspectError::Changed),
            Err(e) => return Err(path_error(e).into()),
        }
        Ok(())
    }
    pub(super) fn confirm(&self, root: &File) -> R<()> {
        let current = dir(root, ".git")?;
        if identity(&current)? != identity(&self.dir)? {
            return Err(InspectError::Changed);
        }
        Self::check_index(&current)
    }
    pub(super) fn open(root: &File, cancel: &'a Cancellation) -> R<Self> {
        let dir = dir(root, ".git")?;
        Self::check_index(&dir)?;
        let mut source = Source {
            root: dir.try_clone().map_err(|_| Error::Io)?,
            remaining: BUDGET,
            cancel,
        };
        let head = source.read("HEAD")?;
        let commit = resolve_head(&head, |path| source.read(path))?;
        let tree = commit_tree(&source.object(&commit, "commit")?, cancel)?.to_owned();
        let raw = source.read("index")?;
        Ok(Self {
            dir,
            head: Sha256::new()
                .chain_update(head)
                .chain_update(commit.as_bytes())
                .chain_update(b"\n")
                .finalize()
                .into(),
            commit,
            index: Sha256::digest(&raw).into(),
            staged: index_entries(&raw, cancel)?,
            tree,
            source,
            trees: BTreeMap::new(),
        })
    }
    pub(super) fn entry(&mut self, path: &str) -> R<Option<Blob>> {
        let mut oid = self.tree.clone();
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            if !self.trees.contains_key(&oid) {
                self.trees
                    .insert(oid.clone(), self.source.object(&oid, "tree")?);
            }
            let data = self.trees.get(&oid).ok_or(Invalid)?;
            self.source.charge(data.len())?;
            let found = tree_entry(data, part.as_bytes(), self.source.cancel)?;
            let Some((mode, id)) = found else {
                return Ok(None);
            };
            match (mode, parts.peek().is_some()) {
                (b"40000", true) => oid = id.iter().map(|b| format!("{b:02x}")).collect(),
                (b"100644" | b"100755", false) => {
                    return Ok(Some(Blob {
                        id,
                        executable: mode == b"100755",
                    }));
                }
                _ => return Err(Unsupported),
            }
        }
        Err(Invalid)
    }
}

#[cfg(test)]
mod tests;
