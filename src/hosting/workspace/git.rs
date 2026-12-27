//! 在显式准入的本地仓库观察授权文件，区分暂存、工作树和后写。
//!
//! 只读采集要求宿主另行许可 Git 元数据访问，不执行 Git 或仓库脚本。
//! 支持有提交的普通 Linux 仓库、松散 SHA-1 引用和对象、普通 v2 索引。
//! 状态按原始字节解释，忽略规则与过滤器不参与。任何失败都应停止本次
//! 核对，保留旧观察并重新确认权限与范围。不能由观察结果推定撤销权。
use super::*;
use sha1::Sha1;

mod reader;

/// HEAD 树条目与索引条目的差异。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Staged {
    Clean,
    Added,
    Modified,
    Deleted,
}
/// 索引条目与工作树原始文本、所有者执行位的差异。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Working {
    Clean,
    Modified,
    /// 在索引中没有条目，包括宿主单独准入的忽略文件。
    Untracked,
}
/// 相邻观察与该打开实例最近一次写入的关系。不能代替原始回执。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attribution {
    /// 没有可关联的新见证，也包括跨实例比较。
    Unattributed,
    /// 与同一实例最近一次确认的写入相符，不能证明业务归属。
    MatchesWrite,
    /// 写入已确认，观察时的对象标记或内容已不同。
    Superseded,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum InspectError {
    /// 包括权限、取消、资源超限及工作树冲突。
    Workspace(Error),
    /// 引用、对象或索引形式超出支持范围。
    Unsupported,
    /// 无法按约定格式验证元数据。
    Invalid,
    /// 观察到活跃索引锁、读中变化或两轮样本不一致。
    Changed,
    /// 授权根或比较的项目绑定不相符。
    DifferentScope,
}
impl From<Error> for InspectError {
    fn from(e: Error) -> Self {
        Self::Workspace(e)
    }
}
impl std::fmt::Display for InspectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Git observation {self:?}")
    }
}
impl std::error::Error for InspectError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Workspace(error) => Some(error),
            _ => None,
        }
    }
}

/// 仅针对授权路径，digest 是工作树原始文本的 SHA-256 十六进制摘要。
#[derive(Debug, PartialEq, Eq)]
pub struct PathStatus {
    pub path: String,
    pub staged: Staged,
    pub working: Working,
    pub digest: String,
}
/// 各层独立变化。工作树同文替换也会改变对象标记。
#[derive(Debug, PartialEq, Eq)]
pub struct PathChange {
    pub path: String,
    pub head_entry_changed: bool,
    pub staged_entry_changed: bool,
    pub working_entry_changed: bool,
    pub attribution: Attribution,
}
/// 全局 HEAD 和索引信号，与授权文件范围内的逐路径变化。
#[derive(Debug, PartialEq, Eq)]
pub struct GitDiff {
    /// HEAD 目标或提交号变化，即使两个分支指向同一提交。
    pub head_changed: bool,
    /// 完整索引字节变化，包括统计缓存及授权清单以外的条目。
    pub index_bytes_changed: bool,
    pub paths: Vec<PathChange>,
}

#[derive(Clone, PartialEq, Eq)]
struct Stamp(u64, u64, i64, i64, u32);
fn stamp(m: &Metadata) -> Stamp {
    Stamp(m.dev(), m.ino(), m.ctime(), m.ctime_nsec(), m.mode())
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct WriteMark {
    input: String,
    target: String,
    digest: String,
    object: Stamp,
}
impl WriteMark {
    pub(super) fn record(
        plan: &Plan,
        target: &str,
        digest: &str,
        installed: &File,
    ) -> Option<Self> {
        let m = installed.metadata().ok()?;
        if m.nlink() != 1 {
            return None;
        }
        Some(Self {
            input: plan.fingerprint().into(),
            target: target.into(),
            digest: digest.into(),
            object: stamp(&m),
        })
    }
}
#[derive(Clone, PartialEq, Eq)]
struct Blob {
    id: [u8; 20],
    executable: bool,
}

#[derive(PartialEq, Eq)]
struct Row {
    head: Option<Blob>,
    index: Option<Blob>,
    disk: Stamp,
    status: PathStatus,
}

fn read_rows(
    repo: &mut reader::Reader<'_>,
    files: BTreeMap<String, String>,
    mut inputs: BTreeMap<String, Stamp>,
    cancel: &Cancellation,
) -> Result<BTreeMap<String, Row>, InspectError> {
    let mut rows = BTreeMap::new();
    for (path, contents) in files {
        check(cancel)?;
        let disk = inputs.remove(&path).ok_or(InspectError::Changed)?;
        let head = repo.entry(&path)?;
        let index = repo.staged.get(path.as_bytes()).cloned();
        let row = Row::observe(&path, &contents, disk, head, index);
        rows.insert(path, row);
    }
    Ok(rows)
}
fn capture_inputs(
    w: &Workspace,
    cancel: &Cancellation,
    inputs: &mut BTreeMap<String, Stamp>,
) -> Result<super::Snapshot, Error> {
    w.capture(|path, file| {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let input = Workspace::read_input(&file)?;
        inputs.insert(path.to_owned(), stamp(&input.1));
        Ok(input)
    })
}
impl Row {
    fn observe(
        path: &str,
        contents: &str,
        disk: Stamp,
        head: Option<Blob>,
        index: Option<Blob>,
    ) -> Self {
        let staged = match (&head, &index) {
            (None, Some(_)) => Staged::Added,
            (Some(_), None) => Staged::Deleted,
            _ if head == index => Staged::Clean,
            _ => Staged::Modified,
        };
        let id = Sha1::new()
            .chain_update(format!("blob {}\0", contents.len()))
            .chain_update(contents.as_bytes())
            .finalize()
            .into();
        let current = Blob {
            id,
            executable: disk.4 & 0o100 != 0,
        };
        let working = match &index {
            None => Working::Untracked,
            Some(v) if v == &current => Working::Clean,
            _ => Working::Modified,
        };
        let status = PathStatus {
            path: path.to_owned(),
            staged,
            working,
            digest: format!("{:x}", Sha256::digest(contents)),
        };
        Self {
            head,
            index,
            disk,
            status,
        }
    }
}
// No Debug for repository observations, object names or raw contents.
/// 两轮独立采样一致的局部观察，不提供全仓干净或原子快照保证。
#[derive(PartialEq, Eq)]
pub struct GitSnapshot {
    workspace: String,
    instance: uuid::Uuid,
    git_dir: (u64, u64),
    commit: String,
    head: [u8; 32],
    index: [u8; 32],
    fingerprint: String,
    rows: BTreeMap<String, Row>,
    latest: Option<WriteMark>,
}

fn check(cancel: &Cancellation) -> Result<(), InspectError> {
    if cancel.is_cancelled() {
        Err(Error::Cancelled.into())
    } else {
        Ok(())
    }
}
impl GitSnapshot {
    /// 仅限受信宿主，在核准元数据读取后传入同一规范绝对根。
    /// 每轮读取、解压和树扫描合计 16 MiB，单文件及单对象解压各限 1 MiB。
    /// 同步调用，单次内核操作和解压期间不保证立即响应取消。
    pub fn capture(
        root: impl AsRef<Path>,
        w: &Workspace,
        cancel: &Cancellation,
    ) -> Result<Self, InspectError> {
        check(cancel)?;
        let authorized = root.as_ref();
        if !authorized.is_absolute() || authorized.as_os_str() != w.path.as_os_str() {
            return Err(InspectError::DifferentScope);
        }
        Self::paired_sample(w, cancel, || {})
    }
    fn paired_sample(
        w: &Workspace,
        cancel: &Cancellation,
        between: impl FnOnce(),
    ) -> Result<Self, InspectError> {
        let a = Self::sample(w, cancel)?;
        between();
        let b = Self::sample(w, cancel)?;
        check(cancel)?;
        if a != b {
            return Err(InspectError::Changed);
        }
        Ok(b)
    }
    fn sample(w: &Workspace, cancel: &Cancellation) -> Result<Self, InspectError> {
        check(cancel)?;
        w.verify_project()?;
        let mut repo = reader::Reader::open(&w.root, cancel)?;
        let mut inputs = BTreeMap::new();
        let snapshot = capture_inputs(w, cancel, &mut inputs)?;
        let rows = read_rows(&mut repo, snapshot.inputs, inputs, cancel)?;
        repo.confirm(&w.root)?;
        w.verify_project()?;
        Ok(Self {
            workspace: w.identity().into(),
            instance: w.scope,
            git_dir: identity(&repo.dir)?,
            commit: repo.commit,
            head: repo.head,
            index: repo.index,
            fingerprint: format!("{:x}", snapshot.version.finalize()),
            rows,
            latest: w.latest.get().cloned(),
        })
    }
    /// 当时的 HEAD 提交号。
    pub fn commit(&self) -> &str {
        &self.commit
    }
    /// 按路径返回所有授权文件的状态，包括没有变化的行。
    pub fn statuses(&self) -> impl Iterator<Item = &PathStatus> {
        self.rows.values().map(|row| &row.status)
    }
    /// 与工作区计划输入可比，不含 Git 元数据。
    pub fn workspace_fingerprint(&self) -> &str {
        &self.fingerprint
    }
    /// 按采集先后比较同一范围，不重新读取磁盘。每次写入前后单独采集，
    /// 逐次关联原计划和回执。后写关系不处理未决意图，也不授予撤销权。
    pub fn compare(&self, next: &Self) -> Result<GitDiff, InspectError> {
        if self.workspace != next.workspace
            || self.git_dir != next.git_dir
            || self.rows.keys().ne(next.rows.keys())
        {
            return Err(InspectError::DifferentScope);
        }
        let mut paths = Vec::new();
        for (path, a) in &self.rows {
            let b = next.rows.get(path).ok_or(InspectError::DifferentScope)?;
            let attribution = match &next.latest {
                Some(m)
                    if self.instance == next.instance
                        && m.input == self.fingerprint
                        && m.target == *path
                        && self.latest != next.latest =>
                {
                    if m.object == b.disk && m.digest == b.status.digest {
                        Attribution::MatchesWrite
                    } else {
                        Attribution::Superseded
                    }
                }
                _ => Attribution::Unattributed,
            };
            paths.push(PathChange {
                path: path.clone(),
                head_entry_changed: a.head != b.head,
                staged_entry_changed: a.index != b.index,
                working_entry_changed: a.disk != b.disk || a.status.digest != b.status.digest,
                attribution,
            });
        }
        Ok(GitDiff {
            head_changed: self.head != next.head,
            index_bytes_changed: self.index != next.index,
            paths,
        })
    }
}

// The exact name has its own metadata grant. Reject a file in an
// ancestor or a tracked subtree below it, including index-only changes.
// An absent worktree entry by itself could be a user's local deletion.
pub(super) fn vacancy(root: &File, name: &str, c: &Cancellation) -> Result<[u8; 32], InspectError> {
    check(c)?;
    let mut r = reader::Reader::open(root, c)?;
    let key = name.as_bytes();
    for path in r.staged.keys() {
        check(c)?;
        if path == key
            || path.strip_prefix(key).is_some_and(|p| p.starts_with(b"/"))
            || key
                .strip_prefix(path.as_slice())
                .is_some_and(|p| p.starts_with(b"/"))
        {
            return Err(Error::Conflict.into());
        }
    }
    if r.entry(name)?.is_some() {
        return Err(Error::Conflict.into());
    }
    r.confirm(root)?;
    let (dev, ino) = identity(&r.dir)?;
    Ok(Sha256::new()
        .chain_update(dev.to_be_bytes())
        .chain_update(ino.to_be_bytes())
        .chain_update(r.head)
        .chain_update(r.index)
        .finalize()
        .into())
}
