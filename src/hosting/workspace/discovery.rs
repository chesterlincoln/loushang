//! Bounded, local, read-only discovery for trusted hosts.
//!
//! Authorize enumeration and **all** matching text locally before opening.
//! This includes new, untracked and ignored files. Never hand this instance
//! to an untrusted tool. Recheck the grant before each call and disclosure.
//! Calls block and cooperate with cancellation. No call authorizes a write,
//! a command, Git access, or sending results to a model.
use super::{Cancellation, Digest, Error, File, Path, PathBuf, Sha256};
use access::{Stamp, allowed, beneath, metadata, unchanged};
use std::sync::Arc;

mod access;
mod lines;
mod scan;
pub use lines::Lines;
#[cfg(test)]
mod tests;

/// One host-approved subtree and suffix set, bound to this open instance.
pub struct Discovery {
    path: PathBuf,
    root: File,
    tree: String,
    dir: File,
    suffixes: Vec<String>,
    owner: Arc<()>,
    roots: Option<super::WorkspaceRoots>,
}

/// Paths and text are case-sensitive. No patterns or shell expansion.
#[derive(Clone, Copy)]
pub enum Query<'a> {
    /// List candidates without reading file contents.
    List,
    /// Find a substring of a project-relative path without reading contents.
    Path(&'a str),
    /// Match a single line fragment in eligible UTF-8 files.
    Literal(&'a str),
}

impl Query<'_> {
    fn validate(self) -> Result<(), Error> {
        if let Query::Path(s) | Query::Literal(s) = self {
            if s.len() > 256 {
                return Err(Error::Limit);
            }
            if s.is_empty() || s.contains(['\n', '\r', '\0']) {
                return Err(Error::Denied);
            }
        }
        Ok(())
    }
}

/// Start of a non-overlapping literal match in the original bytes.
#[derive(PartialEq, Eq, Debug)]
pub struct Location {
    /// One-based, counting LF delimiters.
    pub line: usize,
    /// Zero-based byte offset from the start of the file.
    pub byte: usize,
}

/// A candidate for revalidated reading. This holds no open file or body.
pub struct Found {
    owner: Arc<()>,
    path: String,
    version: Stamp,
    digest: Option<[u8; 32]>,
    locations: Vec<Location>,
}
impl Found {
    /// Relative to the project root, including the chosen subtree.
    pub fn path(&self) -> &str {
        &self.path
    }
    /// Ascending byte order. Empty for both metadata-only queries.
    pub fn locations(&self) -> &[Location] {
        &self.locations
    }
}

/// Reasons observed at least once. No excluded path, count or size is disclosed.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Omission {
    /// Name, path, file kind, link count or suffix is outside the scope.
    Excluded,
    /// Otherwise eligible single-link file larger than 256 KiB.
    TooLarge,
    /// Literal search encountered invalid UTF-8 or NUL.
    NonText,
}

/// Observations during one scan. Concurrent changes can escape observation.
pub struct Report {
    files: Vec<Found>,
    omitted: Vec<Omission>,
}
impl Report {
    /// Sorted by path bytes. Empty is a valid result.
    pub fn files(&self) -> &[Found] {
        &self.files
    }
    /// True if rules excluded entries, including invalid text during a
    /// literal search. Query mismatches do not count as omissions.
    pub fn has_omissions(&self) -> bool {
        !self.omitted.is_empty()
    }

    /// Distinct causes in unspecified order. Treat unknown causes as incomplete.
    pub fn omissions(&self) -> &[Omission] {
        &self.omitted
    }

    fn omit(&mut self, reason: Omission) {
        if !self.omitted.contains(&reason) {
            self.omitted.push(reason);
        }
    }
}

fn active(cancel: &Cancellation) -> Result<(), Error> {
    if cancel.is_cancelled() {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

fn open_tree(
    root: &File,
    tree: &str,
    roots: Option<&super::WorkspaceRoots>,
) -> Result<File, Error> {
    if tree == "."
        && let Some(owner) = roots
    {
        return owner.checked(root.try_clone().map_err(|_| Error::Io));
    }
    let dir = beneath(root, tree)?;
    if !metadata(&dir)?.is_dir() {
        return Err(Error::Denied);
    }
    Ok(dir)
}
fn validate_scope(path: &Path, tree: &str, extensions: &[&str]) -> Result<(), Error> {
    if path.as_os_str().len() > 4096 || tree.len() > 512 || extensions.len() > 16 {
        return Err(Error::Limit);
    }
    if !path.is_absolute()
        || path.as_os_str() != path.components().collect::<PathBuf>().as_os_str()
        || (tree != "." && !allowed(tree))
        || extensions.is_empty()
    {
        return Err(Error::Denied);
    }
    validate_suffixes(extensions)
}
fn validate_suffixes(extensions: &[&str]) -> Result<(), Error> {
    for (i, s) in extensions.iter().enumerate() {
        if s.len() > 16 {
            return Err(Error::Limit);
        }
        if s.is_empty()
            || !s.bytes().all(|b| b.is_ascii_alphanumeric())
            || extensions[..i].contains(s)
        {
            return Err(Error::Denied);
        }
    }
    Ok(())
}
impl Discovery {
    /// Pin a canonical absolute directory and one relative subtree ("." for
    /// the entire project). Supply 1–16 distinct, case-sensitive alphanumeric
    /// suffixes without dots. Does not read any project file or Git settings.
    /// Use [super::WorkspaceRoots::discovery] for a project with private state.
    pub fn open(root: impl AsRef<Path>, tree: &str, extensions: &[&str]) -> Result<Self, Error> {
        Self::bind(root.as_ref(), tree, extensions, None)
    }
    pub(super) fn bind(
        path: &Path,
        tree: &str,
        extensions: &[&str],
        roots: Option<super::WorkspaceRoots>,
    ) -> Result<Self, Error> {
        validate_scope(path, tree, extensions)?;
        let root = match &roots {
            Some(owner) => owner.project_handle()?,
            None => super::revisit(path)?,
        };
        let dir = open_tree(&root, tree, roots.as_ref())?;
        let instance = Self {
            roots,
            path: path.into(),
            root,
            tree: tree.to_owned(),
            dir,
            suffixes: extensions.iter().map(|s| s.to_string()).collect(),
            owner: Arc::new(()),
        };
        instance.verify()?;
        Ok(instance)
    }
    fn verify(&self) -> Result<(), Error> {
        if let Some(roots) = &self.roots {
            if self.tree == "." {
                // The whole-tree handle is a clone of the verified project root.
                return roots.guard(&self.dir);
            }
            roots.guard(&self.root)?;
        } else {
            unchanged(&self.root, &super::revisit(&self.path)?)?;
        }
        unchanged(&self.dir, &beneath(&self.root, &self.tree)?)
    }

    /// Make a fresh observation. Substrings must be 1–256 bytes without
    /// CR, LF or NUL. A budget error returns no partial results.
    pub fn inspect(&self, query: Query<'_>, cancel: &Cancellation) -> Result<Report, Error> {
        active(cancel)?;
        query.validate()?;
        self.verify()?;
        let report = scan::collect(self, query, cancel)?;
        self.verify()?;
        active(cancel)?;
        Ok(report)
    }

    /// Read at most 256 KiB of UTF-8 without NUL. Metadata is checked for
    /// every query, plus content digest for literal matches. Reopening the
    /// same grant creates a distinct instance and invalidates old candidates
    /// for that new instance.
    pub fn read(&self, found: &Found, cancel: &Cancellation) -> Result<String, Error> {
        active(cancel)?;
        if !Arc::ptr_eq(&self.owner, &found.owner) {
            return Err(Error::Denied);
        }
        let buf = self.content(found, cancel)?;
        if let Some(hash) = found.digest
            && <[u8; 32]>::from(Sha256::digest(&buf)) != hash
        {
            return Err(Error::Conflict);
        }
        if buf.contains(&0) {
            return Err(Error::Denied);
        }
        let text = String::from_utf8(buf).map_err(|_| Error::Denied)?;
        active(cancel)?;
        Ok(text)
    }
}
