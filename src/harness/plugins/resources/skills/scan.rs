//! 目录句柄只在单根扫描期间存活。超额时放弃整个根，停止后续根 I/O。
use super::super::package::{digest, valid_body};
use super::*;
use plugins::{MAX_BYTES, forbidden, valid_description};
use rustix::fs::{CWD, Dir, Mode, OFlags, ResolveFlags, openat2};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, VecDeque},
    fs::{File, Metadata},
    io::Read,
    os::{
        fd::AsRawFd,
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::Component,
    sync::Arc,
};

#[derive(Clone, Copy)]
enum Failure {
    Hard(Fault),
    Budget(Limit),
    Stop(Stop),
}
type Out<T> = Result<T, Failure>;
impl From<Fault> for Failure {
    fn from(e: Fault) -> Self {
        Self::Hard(e)
    }
}
impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Self::Hard(Fault::Io(e.kind()))
    }
}
impl From<rustix::io::Errno> for Failure {
    fn from(e: rustix::io::Errno) -> Self {
        std::io::Error::from(e).into()
    }
}
fn stamp(m: &Metadata) -> (u64, u64, u64, u64, i64, i64, i64, i64) {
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
}
fn open_root(path: &Path) -> Result<File, rustix::io::Errno> {
    #[cfg(test)]
    tests::OPEN_ROOTS.set(tests::OPEN_ROOTS.get() + 1);
    Ok(File::from(openat2(
        CWD,
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::NO_SYMLINKS,
    )?))
}
fn open(root: &File, name: &str, dir: bool) -> Out<File> {
    #[cfg(test)]
    if dir {
        tests::OPEN_DIRS.set(tests::OPEN_DIRS.get() + 1);
    } else {
        tests::ITEMS.with_borrow_mut(|names| names.push(name.to_owned()));
        tests::OPEN_ITEMS.set(tests::OPEN_ITEMS.get() + 1);
    }
    let access = if dir {
        OFlags::RDONLY | OFlags::DIRECTORY
    } else {
        OFlags::PATH
    };
    Ok(File::from(openat2(
        root,
        name,
        access | OFlags::CLOEXEC,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_XDEV,
    )?))
}

// 先用 O_PATH 核对类型，再经 procfs 读取同一文件对象，避免误开 FIFO 和设备。
fn read(dir: &File, name: &str, r: &mut Report) -> Out<Vec<u8>> {
    let node = open(dir, name, false)?;
    let before = node.metadata()?;
    if !before.is_file() || before.nlink() != 1 {
        return Err(Fault::Unsafe.into());
    }
    if before.len() > MAX_BYTES as u64 {
        return Err(Fault::Invalid.into());
    }
    let amount = (r.policy.bytes - r.bytes_seen).min(MAX_BYTES);
    let mut buf = Vec::new();
    #[cfg(test)]
    tests::OPEN_PROC.set(tests::OPEN_PROC.get() + 1);
    File::open(format!("/proc/self/fd/{}", node.as_raw_fd()))?
        .take((amount + 1) as u64)
        .read_to_end(&mut buf)?;
    #[cfg(test)]
    tests::READ_BYTES.set(tests::READ_BYTES.get() + buf.len());
    r.bytes_seen += buf.len();
    if stamp(&before) != stamp(&node.metadata()?)
        || stamp(&before) != stamp(&open(dir, name, false)?.metadata()?)
    {
        return Err(Fault::Changed.into());
    }
    if buf.len() > MAX_BYTES {
        return Err(Fault::Invalid.into());
    }
    if r.bytes_seen > r.policy.bytes {
        return Err(Failure::Budget(Limit::Bytes));
    }
    if before.len() != buf.len() as u64 {
        return Err(Fault::Changed.into());
    }
    Ok(buf)
}

fn parse(bytes: &[u8]) -> Out<(String, String, bool, String)> {
    let input = std::str::from_utf8(bytes)
        .map_err(|_| Fault::Invalid)?
        .replace("\r\n", "\n");
    let rest = input.strip_prefix("---\n").ok_or(Fault::Invalid)?;
    let (header, text) = rest.split_once("\n---\n").ok_or(Fault::Invalid)?;
    let (mut name, mut description, mut manual) = (None, None, None);
    for line in header.split('\n') {
        let (key, v) = line.split_once(": ").ok_or(Fault::Invalid)?;
        match key {
            "name" if name.is_none() => name = Some(v),
            "description" if description.is_none() => description = Some(v),
            "disable-model-invocation" if manual.is_none() => {
                manual = Some(v.parse::<bool>().map_err(|_| Fault::Invalid)?)
            }
            _ => return Err(Fault::Invalid.into()),
        }
    }
    let n = name.ok_or(Fault::Invalid)?;
    let d = description.ok_or(Fault::Invalid)?;
    if !(1..=64).contains(&n.len())
        || !n
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || matches!(n, "skill" | "prompt")
        || !valid_description(d)
        || !valid_body(text)
    {
        return Err(Fault::Invalid.into());
    }
    Ok((n.into(), d.into(), manual.unwrap_or(false), text.into()))
}

struct Rule(String);
impl Rule {
    fn matches(&self, name: &str) -> bool {
        match self.0.split_once('*') {
            Some((a, b)) => {
                name.len() >= a.len() + b.len() && name.starts_with(a) && name.ends_with(b)
            }
            None => self.0 == name,
        }
    }
}
fn ignore(bytes: &[u8], rules: &mut Vec<Arc<Rule>>, total: &mut usize) -> Out<()> {
    for line in std::str::from_utf8(bytes)
        .map_err(|_| Fault::Invalid)?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let value = line.strip_suffix('/').unwrap_or(line);
        if value.is_empty()
            || value.trim() != value
            || value.contains('\u{feff}')
            || value.len() > 128
            || value.contains(['!', '/', '?', '[', ']', '\\'])
            || value.matches('*').count() > 1
            || value.chars().any(forbidden)
        {
            return Err(Fault::Invalid.into());
        }
        *total += 1;
        if *total > 256 {
            return Err(Failure::Budget(Limit::Rules));
        }
        rules.push(Arc::new(Rule(value.into())));
    }
    Ok(())
}
struct Capture {
    origin: Origin,
    entry: Entry,
    file: Found,
}
fn capture(bytes: Vec<u8>, i: usize, relative: String, key: &str) -> Out<Capture> {
    let (name, description, manual_only, text) = parse(&bytes)?;
    let directory = digest(&format!("{key}/{relative}"));
    let token = format!("n{}", &directory[..63]);
    let revision = Revision {
        id: token.clone(),
        digest: format!("{:x}", Sha256::digest(&bytes)),
    };
    let origin = Origin {
        source: Source::Local {
            directory,
            name: "SKILL.md".into(),
        },
        revision,
        root: Some(i),
        relative: Some(relative),
        dependencies: vec![],
        admit: false,
    };
    let entry = Entry {
        owner: 0,
        name,
        kind: Kind::Skill,
        description,
        manual_only,
        bytes: text.len(),
        digest: digest(&text),
        state: State::Selected,
        route: token,
    };
    Ok(Capture {
        origin,
        entry,
        file: Found { bytes, text },
    })
}

// 已枚举到的名称必须先检查。仅合法且未重复的额外项可证明超额，不能保留或打开。
fn check_name(names: &mut BTreeSet<String>, raw: &[u8], over_limit: bool) -> Out<()> {
    let name = std::str::from_utf8(raw).map_err(|_| Fault::Path)?;
    if name.chars().any(forbidden) {
        return Err(Fault::Path.into());
    }
    if names.contains(name) {
        return Err(Fault::Changed.into());
    }
    if over_limit {
        return Err(Failure::Budget(Limit::Entries));
    }
    names.insert(name.to_owned());
    Ok(())
}

fn directory_names(
    dir: &File,
    r: &mut Report,
    poll: &mut impl FnMut() -> Result<(), Stop>,
) -> Out<BTreeSet<String>> {
    let mut names = BTreeSet::new();
    for e in Dir::read_from(dir)? {
        poll().map_err(Failure::Stop)?;
        let item = e?;
        let raw = item.file_name().to_bytes();
        if raw == b"." || raw == b".." {
            continue;
        }
        #[cfg(test)]
        tests::ITERATED.set(tests::ITERATED.get() + 1);
        r.entries_seen += 1;
        check_name(&mut names, raw, r.entries_seen > r.policy.entries)?;
    }
    Ok(names)
}
fn tree(
    i: usize,
    root: &Root<'_>,
    r: &mut Report,
    seen: &mut BTreeSet<(u64, u64)>,
    rules_seen: &mut usize,
    poll: &mut impl FnMut() -> Result<(), Stop>,
) -> Out<Vec<Capture>> {
    let fd = match open_root(root.path) {
        Err(rustix::io::Errno::NOENT) if !root.required => {
            r.roots[i].coverage = Coverage::Absent;
            return Ok(vec![]);
        }
        Err(rustix::io::Errno::NOENT) => return Err(Fault::Missing.into()),
        other => other?,
    };
    let m = fd.metadata()?;
    if !seen.insert((m.dev(), m.ino())) {
        return Err(Fault::Duplicate.into());
    }
    r.roots[i].key = digest(&format!("{}:{}:{}", r.roots[i].key, m.dev(), m.ino()));
    let mut found = vec![];
    let mut dirs = VecDeque::from([(String::new(), 0usize, Vec::<Arc<Rule>>::new(), stamp(&m))]);
    let mut visited = vec![];
    while let Some((rel, depth, mut rules, expected)) = dirs.pop_front() {
        poll().map_err(Failure::Stop)?;
        let path = if rel.is_empty() { "." } else { &rel };
        let dir = open(&fd, path, true)?;
        if expected != stamp(&dir.metadata()?) {
            return Err(Fault::Changed.into());
        }
        let names = directory_names(&dir, r, poll)?;
        let prefix = if rel.is_empty() {
            String::new()
        } else {
            format!("{rel}/")
        };
        if names.contains("SKILL.md") {
            let bytes = read(&dir, "SKILL.md", r)?;
            found.push(capture(
                bytes,
                i,
                format!("{prefix}SKILL.md"),
                &r.roots[i].key,
            )?);
        } else if depth == r.policy.depth {
            r.depth_boundaries += 1;
        } else {
            for file in [".gitignore", ".ignore", ".fdignore"] {
                if names.contains(file) {
                    poll().map_err(Failure::Stop)?;
                    ignore(&read(&dir, file, r)?, &mut rules, rules_seen)?;
                }
            }
            'children: for name in names {
                if name.starts_with('.') || name == "node_modules" {
                    continue;
                }
                for rule in &rules {
                    if r.matches_seen == r.policy.matches {
                        return Err(Failure::Budget(Limit::Matches));
                    }
                    r.matches_seen += 1;
                    if rule.matches(&name) {
                        continue 'children;
                    }
                }
                poll().map_err(Failure::Stop)?;
                let info = open(&dir, &name, false)?.metadata()?;
                if info.is_dir() {
                    dirs.push_back((
                        format!("{prefix}{name}"),
                        depth + 1,
                        rules.clone(),
                        stamp(&info),
                    ));
                }
            }
        }
        if expected != stamp(&dir.metadata()?) {
            return Err(Fault::Changed.into());
        }
        visited.push((path.to_owned(), expected));
    }
    // 只对完整遍历的根复查全部目录。文件按各自读取时刻冻结。
    for (path, expected) in visited {
        poll().map_err(Failure::Stop)?;
        if expected != stamp(&open(&fd, &path, true)?.metadata()?) {
            return Err(Fault::Changed.into());
        }
    }
    if stamp(&m) != stamp(&open_root(root.path)?.metadata()?) {
        return Err(Fault::Changed.into());
    }
    r.roots[i].coverage = Coverage::Complete;
    Ok(found)
}
pub(super) fn run(
    roots: &[Root<'_>],
    policy: Policy,
    published: bool,
    poll: &mut impl FnMut() -> Result<(), Stop>,
) -> Result<(Report, Vec<Found>), Error> {
    if roots.len() > MAX_ROOTS
        || policy.depth > 32
        || !(1..=4096).contains(&policy.entries)
        || !(1..=8388608).contains(&policy.bytes)
        || !(1..=65536).contains(&policy.matches)
    {
        return Err(Error::Configuration);
    }
    let mut observations = Vec::new();
    for (i, root) in roots.iter().enumerate() {
        let path = root.path;
        if !path.is_absolute()
            || path.as_os_str().as_bytes().len() > MAX_ROOT_PATH_BYTES
            || path.components().any(|c| c == Component::ParentDir)
        {
            return Err(Error::Root(i, Fault::Path));
        }
        if roots[..i]
            .iter()
            .any(|r| path.starts_with(r.path) || r.path.starts_with(path))
        {
            return Err(Error::Root(i, Fault::Duplicate));
        }
        let key = fingerprint::root(root.rank, path.as_os_str().as_bytes());
        observations.push(Observation {
            key,
            rank: root.rank,
            required: root.required,
            coverage: Coverage::Skipped,
        });
    }
    let mut r = Report {
        fingerprint: String::new(),
        policy,
        roots: observations,
        complete: true,
        barrier: None,
        entries_seen: 0,
        bytes_seen: 0,
        matches_seen: 0,
        depth_boundaries: 0,
        sources: vec![],
        entries: vec![],
    };
    let mut found = vec![];
    let mut order: Vec<_> = (0..roots.len()).collect();
    order.sort_by_key(|i| roots[*i].rank);
    let mut seen = BTreeSet::new();
    let mut rules = 0;
    poll().map_err(Error::Stopped)?;
    for i in order {
        poll().map_err(Error::Stopped)?;
        match tree(i, &roots[i], &mut r, &mut seen, &mut rules, poll) {
            Ok(files) => {
                for mut f in files {
                    f.entry.owner = r.sources.len();
                    r.sources.push(f.origin);
                    r.entries.push(f.entry);
                    found.push(f.file);
                }
            }
            Err(Failure::Hard(f)) => return Err(Error::Root(i, f)),
            Err(Failure::Stop(s)) => return Err(Error::Stopped(s)),
            Err(Failure::Budget(limit)) => {
                poll().map_err(Error::Stopped)?;
                r.complete = false;
                r.barrier = Some(roots[i].rank);
                r.roots[i].coverage = Coverage::Incomplete(limit);
                if published
                    || r.roots
                        .iter()
                        .any(|o| o.required && o.coverage != Coverage::Complete)
                {
                    return Err(Error::Incomplete { index: i, limit });
                }
                break;
            }
        }
    }
    Ok((r, found))
}

#[cfg(test)]
mod name_tests {
    use super::*;

    #[test]
    fn never_store_excess_and_never_treat_a_duplicate_as_budget_exhaustion() {
        let mut names = BTreeSet::from(["known".to_string()]);
        let initial = names.clone();
        for over_limit in [false, true] {
            assert!(matches!(
                check_name(&mut names, b"known", over_limit),
                Err(Failure::Hard(Fault::Changed))
            ));
            for raw in [b"bad\n".as_slice(), &[0xff], "bad\u{202e}".as_bytes()] {
                assert!(matches!(
                    check_name(&mut names, raw, over_limit),
                    Err(Failure::Hard(Fault::Path))
                ));
            }
        }
        assert!(matches!(
            check_name(&mut names, b"extra", true),
            Err(Failure::Budget(Limit::Entries))
        ));
        assert_eq!(names, initial);
    }
}
