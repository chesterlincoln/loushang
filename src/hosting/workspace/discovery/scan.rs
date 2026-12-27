use super::super::{MAX_FILE, SAFE, path_error};
use super::{
    Cancellation, Discovery, Error, Found, Location, Omission, Query, Report, Stamp, active,
    allowed, beneath, metadata, unchanged,
};
use rustix::fs::{Dir, Mode, OFlags, openat};
use sha2::{Digest, Sha256};
use std::fs::{File, Metadata};
use std::os::unix::fs::MetadataExt;

const MAX_DEPTH: usize = 32;
const MAX_ENTRIES: usize = 8192;
const MAX_CANDIDATES: usize = 2048;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_HITS: usize = 4096;

struct Scan<'a> {
    scope: &'a Discovery,
    query: Query<'a>,
    cancel: &'a Cancellation,
    entries: usize,
    candidates: usize,
    bytes: usize,
    hits: usize,
    report: Report,
}

pub(super) fn collect(
    scope: &Discovery,
    query: Query<'_>,
    cancel: &Cancellation,
) -> Result<Report, Error> {
    let mut scan = Scan {
        scope,
        query,
        cancel,
        entries: 0,
        candidates: 0,
        bytes: 0,
        hits: 0,
        report: Report {
            files: vec![],
            omitted: vec![],
        },
    };
    scan.visit("", &scope.dir, 0)?;
    let mut report = scan.report;
    report.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    if report.files.windows(2).any(|w| w[0].path == w[1].path) {
        return Err(Error::Conflict);
    }
    Ok(report)
}

fn entries(dir: &File) -> Result<Dir, Error> {
    let reader = openat(
        dir,
        ".",
        SAFE | OFlags::RDONLY | OFlags::DIRECTORY,
        Mode::empty(),
    )
    .map_err(path_error)?;
    Dir::new(reader).map_err(path_error)
}

impl Scan<'_> {
    fn visit(&mut self, prefix: &str, dir: &File, depth: usize) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        active(self.cancel)?;
        for item in entries(dir)? {
            active(self.cancel)?;
            let entry = item.map_err(|_| Error::Io)?;
            let name = entry.file_name().to_bytes();
            if !matches!(name, b"." | b"..") {
                self.entry(prefix, name, depth)?;
            }
        }
        Ok(())
    }

    fn entry(&mut self, prefix: &str, name: &[u8], depth: usize) -> Result<(), Error> {
        self.entries += 1;
        if self.entries > MAX_ENTRIES {
            return Err(Error::Limit);
        }
        let Ok(name) = std::str::from_utf8(name) else {
            self.report.omit(Omission::Excluded);
            return Ok(());
        };
        let rel = format!("{prefix}{name}");
        let path = if self.scope.tree == "." {
            rel.clone()
        } else {
            format!("{}/{rel}", self.scope.tree)
        };
        if !allowed(&path) {
            self.report.omit(Omission::Excluded);
            return Ok(());
        }
        // Resolve each name afresh from the pinned subtree. A moved
        // directory being iterated does not redirect subsequent opens.
        let item = beneath(&self.scope.dir, &rel)?;
        let m = metadata(&item)?;
        if m.is_dir() {
            self.visit(&format!("{rel}/"), &item, depth + 1)?;
            return unchanged(&item, &beneath(&self.scope.dir, &rel)?);
        }
        self.file(path, name, &m)
    }

    fn file(&mut self, path: String, name: &str, m: &Metadata) -> Result<(), Error> {
        let selected = name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| self.scope.suffixes.iter().any(|s| s == ext));
        if !selected || !m.is_file() || m.nlink() != 1 {
            self.report.omit(Omission::Excluded);
        } else if m.len() > MAX_FILE as u64 {
            self.report.omit(Omission::TooLarge);
        } else {
            self.candidate(path, m)?;
        }
        Ok(())
    }

    fn candidate(&mut self, path: String, m: &Metadata) -> Result<(), Error> {
        self.candidates += 1;
        if self.candidates > MAX_CANDIDATES {
            return Err(Error::Limit);
        }
        let mut found = Found {
            owner: self.scope.owner.clone(),
            path,
            version: Stamp::from(m),
            digest: None,
            locations: vec![],
        };
        let matches = match self.query {
            Query::List => true,
            Query::Path(s) => found.path.contains(s),
            Query::Literal(s) => self.locate(&mut found, s, m.len() as usize)?,
        };
        if matches {
            self.report.files.push(found);
        }
        Ok(())
    }

    fn locate(&mut self, found: &mut Found, needle: &str, len: usize) -> Result<bool, Error> {
        self.bytes += len;
        if self.bytes > MAX_BYTES {
            return Err(Error::Limit);
        }
        let bytes = self.scope.content(found, self.cancel)?;
        let Some(text) = std::str::from_utf8(&bytes)
            .ok()
            .filter(|s| !s.contains('\0'))
        else {
            self.report.omit(Omission::NonText);
            return Ok(false);
        };
        let (mut line, mut prev) = (1, 0);
        for (byte, _) in text.match_indices(needle) {
            self.hits += 1;
            if self.hits > MAX_HITS {
                return Err(Error::Limit);
            }
            line += bytes[prev..byte].iter().filter(|&&b| b == b'\n').count();
            prev = byte;
            found.locations.push(Location { line, byte });
        }
        if found.locations.is_empty() {
            return Ok(false);
        }
        found.digest = Some(Sha256::digest(&bytes).into());
        Ok(true)
    }
}
