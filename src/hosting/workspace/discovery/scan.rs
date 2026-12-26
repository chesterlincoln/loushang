use super::super::{MAX_FILE, SAFE, path_error};
use super::{
    Cancellation, Discovery, Error, Found, Location, Query, Report, Stamp, active, allowed,
    beneath, metadata, unchanged,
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
            omitted: false,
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

impl Scan<'_> {
    fn visit(&mut self, prefix: &str, dir: &File, depth: usize) -> Result<(), Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Limit);
        }
        active(self.cancel)?;
        let reader = openat(
            dir,
            ".",
            SAFE | OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
        )
        .map_err(path_error)?;
        for item in Dir::new(reader).map_err(path_error)? {
            active(self.cancel)?;
            let entry = item.map_err(|_| Error::Io)?;
            let name = entry.file_name().to_bytes();
            if name == b"." || name == b".." {
                continue;
            }
            self.entries += 1;
            if self.entries > MAX_ENTRIES {
                return Err(Error::Limit);
            }
            let Ok(name) = std::str::from_utf8(name) else {
                self.report.omitted = true;
                continue;
            };
            let rel = format!("{prefix}{name}");
            let path = if self.scope.tree == "." {
                rel.clone()
            } else {
                format!("{}/{rel}", self.scope.tree)
            };
            if !allowed(&path) {
                self.report.omitted = true;
                continue;
            }
            // Resolve each name afresh from the pinned subtree. A moved
            // directory being iterated does not redirect subsequent opens.
            let item = beneath(&self.scope.dir, &rel)?;
            let m = metadata(&item)?;
            if m.is_dir() {
                self.visit(&format!("{rel}/"), &item, depth + 1)?;
                unchanged(&item, &beneath(&self.scope.dir, &rel)?)?;
            } else if m.is_file()
                && m.nlink() == 1
                && m.len() <= MAX_FILE as u64
                && name
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| self.scope.suffixes.iter().any(|s| s == ext))
            {
                self.candidate(path, &m)?;
            } else {
                self.report.omitted = true;
            }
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
        match self.query {
            Query::List => (),
            Query::Path(s) if !found.path.contains(s) => return Ok(()),
            Query::Path(_) => (),
            Query::Literal(s) => {
                self.bytes += m.len() as usize;
                if self.bytes > MAX_BYTES {
                    return Err(Error::Limit);
                }
                let bytes = self.scope.content(&found, self.cancel)?;
                let Some(text) = std::str::from_utf8(&bytes)
                    .ok()
                    .filter(|s| !s.contains('\0'))
                else {
                    self.report.omitted = true;
                    return Ok(());
                };
                let (mut line, mut prev) = (1, 0);
                for (byte, _) in text.match_indices(s) {
                    self.hits += 1;
                    if self.hits > MAX_HITS {
                        return Err(Error::Limit);
                    }
                    line += bytes[prev..byte].iter().filter(|&&b| b == b'\n').count();
                    prev = byte;
                    found.locations.push(Location { line, byte });
                }
                if found.locations.is_empty() {
                    return Ok(());
                }
                found.digest = Some(Sha256::digest(&bytes).into());
            }
        }
        self.report.files.push(found);
        Ok(())
    }
}
