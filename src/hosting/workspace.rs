//! Linux directory-relative access. Never resolve an untrusted path as a host path.
use super::*;
use rustix::fs::{Mode, OFlags, openat};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions, Permissions},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    },
    path::{Path, PathBuf},
};

const MAX_FILE: usize = 256 * 1024;
const TOTAL: usize = 4 * 1024 * 1024;
const SAFE: OFlags = OFlags::NOFOLLOW
    .union(OFlags::CLOEXEC)
    .union(OFlags::NONBLOCK);

struct Snapshot {
    inputs: BTreeMap<String, String>,
    version: Sha256,
    size: usize,
}
pub struct Workspace {
    path: PathBuf,
    root: File,
    grants: BTreeMap<String, bool>,
    command: Command,
    scope: uuid::Uuid,
    identity: String,
    pending: Option<check::Pending>,
}
fn valid(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').all(|c| {
            let s = c.to_ascii_lowercase();
            (1..=128).contains(&c.len())
                && !c.starts_with(['.', '-'])
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
                && !matches!(
                    s.as_str(),
                    "id_rsa"
                        | "id_ed25519"
                        | "credentials"
                        | "credentials.json"
                        | "secrets.json"
                        | "secrets.toml"
                )
                && ![".pem", ".key", ".p12", ".pfx", ".env"]
                    .iter()
                    .any(|ext| s.ends_with(ext))
        })
}
fn hash(h: &mut Sha256, data: &[u8]) {
    h.update((data.len() as u64).to_be_bytes());
    h.update(data);
}
fn directory(path: &Path) -> Result<File, Error> {
    OpenOptions::new()
        .read(true)
        .custom_flags((SAFE | OFlags::DIRECTORY).bits() as i32)
        .open(path)
        .map_err(|_| Error::Denied)
}
fn identity(file: &File) -> Result<(u64, u64), Error> {
    let m = file.metadata().map_err(|_| Error::Io)?;
    Ok((m.dev(), m.ino()))
}
impl Workspace {
    pub fn open(
        root: impl AsRef<Path>,
        grants: Vec<Grant>,
        command: Command,
    ) -> Result<Self, Error> {
        if grants.len() > 64
            || command.timeout.is_zero()
            || command.timeout > Duration::from_secs(60)
            || command.argv.len() > 64
            || command.argv.iter().any(|s| s.len() > 4096)
        {
            return Err(Error::Limit);
        }
        if grants.is_empty()
            || !command.argv.first().is_some_and(|s| {
                s.strip_prefix("/usr/bin/")
                    .is_some_and(|n| !n.contains('/') && valid(n))
            })
            || command
                .argv
                .iter()
                .any(|s| s.chars().any(char::is_control) || visible(s) != *s)
        {
            return Err(Error::Denied);
        }
        let mut selected = BTreeMap::new();
        for g in grants {
            if !valid(&g.path) || selected.insert(g.path, g.writable).is_some() {
                return Err(Error::Denied);
            }
        }
        let root_fd = directory(root.as_ref())?;
        let path = root.as_ref().canonicalize().map_err(|_| Error::Io)?;
        let mut binding = Sha256::new();
        hash(&mut binding, path.as_os_str().as_encoded_bytes());
        let (device, inode) = identity(&root_fd)?;
        binding.update(device.to_be_bytes());
        binding.update(inode.to_be_bytes());
        for (name, writable) in &selected {
            hash(&mut binding, name.as_bytes());
            binding.update([*writable as u8]);
        }
        for arg in &command.argv {
            hash(&mut binding, arg.as_bytes())
        }
        binding.update(command.timeout.as_nanos().to_be_bytes());
        let w = Self {
            path,
            root: root_fd,
            grants: selected,
            command,
            scope: uuid::Uuid::new_v4(),
            pending: None,
            identity: format!("{:x}", binding.finalize()),
        };
        w.snapshot()?;
        Ok(w)
    }
    /// Stable across reopens with the same directory, grants and command.
    pub fn identity(&self) -> &str {
        &self.identity
    }
    pub fn writable(&self, path: &str) -> bool {
        self.grants.get(path) == Some(&true)
    }
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.grants.keys().map(String::as_str)
    }
    fn parent<'a>(&self, path: &'a str) -> Result<(File, &'a str), Error> {
        if !self.grants.contains_key(path) {
            return Err(Error::Denied);
        }
        if identity(&directory(&self.path)?)? != identity(&self.root)? {
            return Err(Error::Conflict);
        }
        let mut fd = self.root.try_clone().map_err(|_| Error::Io)?;
        let mut parts = path.split('/');
        let name = parts.next_back().ok_or(Error::Denied)?;
        for part in parts {
            fd = openat(
                &fd,
                part,
                SAFE | OFlags::DIRECTORY | OFlags::RDONLY,
                Mode::empty(),
            )
            .map_err(|_| Error::Denied)?
            .into();
        }
        Ok((fd, name))
    }
    fn input(&self, path: &str) -> Result<(String, std::fs::Metadata), Error> {
        let (dir, name) = self.parent(path)?;
        let file: File = openat(&dir, name, SAFE | OFlags::RDONLY, Mode::empty())
            .map_err(|_| Error::Denied)?
            .into();
        let m = file.metadata().map_err(|_| Error::Io)?;
        if !m.is_file() || m.nlink() != 1 {
            return Err(Error::Denied);
        }
        if m.len() > MAX_FILE as u64 {
            return Err(Error::Limit);
        }
        let mut text = String::new();
        (&file)
            .take(MAX_FILE as u64 + 1)
            .read_to_string(&mut text)
            .map_err(|_| Error::Denied)?;
        let end = file.metadata().map_err(|_| Error::Io)?;
        if text.len() as u64 != m.len()
            || m.ctime() != end.ctime()
            || m.ctime_nsec() != end.ctime_nsec()
        {
            return Err(Error::Conflict);
        }
        if text.contains('\0') {
            return Err(Error::Denied);
        }
        Ok((text, m))
    }
    pub fn read(&self, path: &str) -> Result<String, Error> {
        Ok(self.input(path)?.0)
    }
    fn snapshot(&self) -> Result<Snapshot, Error> {
        let mut version = Sha256::new();
        version.update(self.identity.as_bytes());
        let mut size = 0;
        let mut inputs = BTreeMap::new();
        for path in self.files() {
            let (text, m) = self.input(path)?;
            size += text.len();
            if size > TOTAL {
                return Err(Error::Limit);
            }
            for n in [
                m.dev(),
                m.ino(),
                m.mode() as u64,
                m.ctime() as u64,
                m.ctime_nsec() as u64,
            ] {
                version.update(n.to_be_bytes());
            }
            hash(&mut version, text.as_bytes());
            inputs.insert(path.into(), text);
        }
        Ok(Snapshot {
            inputs,
            version,
            size,
        })
    }
    pub fn fingerprint(&self) -> Result<String, Error> {
        Ok(format!("{:x}", self.snapshot()?.version.finalize()))
    }
    fn version(&self, snapshot: &Snapshot, op: &Operation) -> Result<String, Error> {
        let mut h = snapshot.version.clone();
        h.update(self.scope.as_bytes());
        if let Operation::Write { path, text } = op {
            if self.grants.get(path) != Some(&true) || text.contains('\0') {
                return Err(Error::Denied);
            }
            let before = snapshot.inputs.get(path).ok_or(Error::Denied)?;
            if text.len() > MAX_FILE || snapshot.size - before.len() + text.len() > TOTAL {
                return Err(Error::Limit);
            }
            hash(&mut h, path.as_bytes());
            hash(&mut h, text.as_bytes());
        }
        Ok(format!("{:x}", h.finalize()))
    }
    pub fn plan(&self, operation: Operation) -> Result<Plan, Error> {
        let snap = self.snapshot()?;
        let version = self.version(&snap, &operation)?;
        let preview = match &operation {
            Operation::Write { path, text } => {
                let before = snap.inputs.get(path).ok_or(Error::Denied)?;
                let diff = similar::TextDiff::configure()
                    .timeout(Duration::from_millis(200))
                    .diff_lines(before, text);
                // A deadline may yield a coarser edit. Never display an incomplete edit.
                let mut old = String::new();
                let mut new = String::new();
                for change in diff.iter_all_changes() {
                    if change.tag() != similar::ChangeTag::Insert {
                        old.push_str(change.value())
                    }
                    if change.tag() != similar::ChangeTag::Delete {
                        new.push_str(change.value())
                    }
                }
                if &old != before || &new != text {
                    return Err(Error::Conflict);
                }
                format!(
                    "只替换 {path}，上限 256 KiB\n{}",
                    diff.unified_diff()
                        .header(&format!("a/{path}"), &format!("b/{path}"))
                )
            }
            Operation::Check => format!(
                "只读验证 {:?}，输入 {:?}，限时 {:?}，无网络，输出各限 64 KiB，临时区和构建区各 64 MiB，不回写仓库",
                self.command.argv,
                self.files().collect::<Vec<_>>(),
                self.command.timeout
            ),
        };
        Ok(Plan {
            fingerprint: format!("{:x}", snap.version.finalize()),
            operation,
            version,
            preview: visible(&preview),
        })
    }
    /// Accept one pre-approved check. Acceptance is not proof of launch.
    pub fn start_check(&mut self, plan: Plan, cancel: &Cancellation) -> Result<Check, Error> {
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if plan.operation != Operation::Check {
            return Err(Error::Denied);
        }
        let snapshot = self.snapshot()?;
        if self.version(&snapshot, &plan.operation)? != plan.version {
            return Err(Error::Conflict);
        }
        let pending = check::Pending::start(self.command.clone(), snapshot.inputs, cancel)?;
        let handle = pending.handle.clone();
        self.pending = Some(pending);
        Ok(handle)
    }
    /// Find this instance's uncollected check, including one already finished.
    pub fn pending_check(&self) -> Option<Check> {
        self.pending.as_ref().map(|p| p.handle.clone())
    }
    /// Dropping this wait keeps the check. On Unknown, recheck pending_check
    /// for cleanup debt and reconcile the original intent; never auto-retry.
    pub async fn finish_check(&mut self, check: &Check) -> Result<Effect, Error> {
        check::collect(&mut self.pending, check).await
    }
    pub async fn execute(&mut self, plan: Plan, cancel: &Cancellation) -> Result<Effect, Error> {
        if self.pending.is_some() {
            return Err(Error::Busy);
        }
        if plan.operation == Operation::Check {
            let handle = self.start_check(plan, cancel)?;
            return self.finish_check(&handle).await;
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let snapshot = self.snapshot()?;
        if self.version(&snapshot, &plan.operation)? != plan.version {
            return Err(Error::Conflict);
        }
        tokio::task::yield_now().await;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        match &plan.operation {
            Operation::Write { path, text } => {
                let (dir, name) = self.parent(path)?;
                let (before, meta) = self.input(path)?;
                let mut tmp =
                    tempfile::NamedTempFile::new_in(format!("/proc/self/fd/{}", dir.as_raw_fd()))
                        .map_err(|_| Error::Io)?;
                tmp.write_all(text.as_bytes()).map_err(|_| Error::Io)?;
                tmp.as_file()
                    .set_permissions(Permissions::from_mode(meta.mode() & 0o777))
                    .map_err(|_| Error::Io)?;
                tmp.as_file().sync_all().map_err(|_| Error::Io)?;
                if self.version(&self.snapshot()?, &plan.operation)? != plan.version
                    || identity(&dir)? != identity(&self.parent(path)?.0)?
                {
                    return Err(Error::Conflict);
                }
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                let dest = tmp.path().with_file_name(name);
                tmp.persist(dest).map_err(|_| Error::Io)?;
                dir.sync_all().map_err(|_| Error::Unknown)?;
                Ok(Effect::Written {
                    before: format!("{:x}", Sha256::digest(before)),
                    after: format!("{:x}", Sha256::digest(text)),
                    diff: plan.preview,
                })
            }
            Operation::Check => Err(Error::Denied),
        }
    }
}

#[cfg(test)]
#[tokio::test]
async fn execute_checks_size_even_on_internally_corrupted_plan() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("f"), "initial").unwrap();
    let mut w = Workspace::open(
        dir.path(),
        vec![Grant {
            path: "f".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap();
    let mut p = w
        .plan(Operation::Write {
            path: "f".into(),
            text: "ok".into(),
        })
        .unwrap();
    p.operation = Operation::Write {
        path: "f".into(),
        text: "x".repeat(256 * 1024 + 1),
    };
    assert_eq!(w.execute(p, &Cancellation::new()).await, Err(Error::Limit));
    assert_eq!(w.read("f").unwrap(), "initial");
}
