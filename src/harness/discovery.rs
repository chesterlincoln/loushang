//! Scoped session discovery and authorized branching for a trusted local host.
//! Never send raw observations, visibility decisions or log positions to a client.
use super::{
    Binding, Entry, Error, ResumeSelection, SessionDirectory, SessionSummary,
    inputs::{Checkpoint, Request},
};
use std::{
    fs::File,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

mod map;
mod recall;
pub use map::Branch;
pub use recall::Preview;

/// Stable, host-issued identities. Replace the generation on every change of
/// authority, connection, selection or registration, even when switching back.
#[derive(Clone, PartialEq, Eq)]
pub struct Grant {
    pub product: String,
    pub project: String,
    pub source: String,
    pub viewer: String,
    pub target: String,
    pub generation: u64,
}

/// Disclosure after binding checks. Listing a title never grants text access.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Hidden,
    TitleOnly,
    Inputs,
}

/// Implement only inside the trusted host. Hold the registered root lease
/// throughout each synchronous operation. Serialize final delivery with
/// revocation. Decisions must be fast and must not perform business writes.
pub trait Access {
    /// None unless authorized to inspect the entire private source.
    fn current(&self) -> Option<&Grant>;
    /// Match the opened directory against the independent live lease.
    fn confirm(&self, root: &File) -> bool;
    fn stopped(&self) -> bool;
    fn visibility(&self, binding: &Binding) -> Visibility;
    /// Verify user origin, target and text against trusted intent. None means
    /// uncertain (fail the whole preview), Some(false) intentionally hidden.
    /// A submission accompanies an Input, never a Begin.
    fn include(
        &self,
        binding: &Binding,
        entry: &Entry,
        submitted: Option<&Request>,
    ) -> Option<bool>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Issue {
    Session(Error),
    Incomplete,
    Cancelled,
    TimedOut,
}

impl From<Error> for Issue {
    fn from(value: Error) -> Self {
        Self::Session(value)
    }
}

impl std::fmt::Display for Issue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "discovery {self:?}")
    }
}
impl std::error::Error for Issue {}

/// A row holds metadata only. No writer, file descriptor or input text.
pub struct Row {
    grant: Arc<Grant>,
    summary: SessionSummary,
    visibility: Visibility,
    complete: bool,
}

impl Row {
    pub fn grant(&self) -> &Grant {
        &self.grant
    }
    pub fn id(&self) -> &str {
        &self.summary.binding().session
    }
    /// Untrusted display text. Escape for the destination.
    pub fn title(&self) -> Option<&str> {
        self.summary.title()
    }
    /// Only eligible for a fresh check. Even a readable row may become stale.
    pub fn readable(&self) -> bool {
        self.check().is_ok()
    }
    fn check(&self) -> Result<(), Issue> {
        if !self.complete {
            return Err(Issue::Incomplete);
        }
        if self.visibility != Visibility::Inputs {
            return Err(Error::Denied.into());
        }
        Ok(())
    }
}

pub struct Listing {
    rows: Vec<Row>,
    gaps: Vec<Error>,
}
impl Listing {
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    /// Nonempty disables every row. A gap is a diagnostic, not an omission count.
    pub fn gaps(&self) -> &[Error] {
        &self.gaps
    }
}

/// Read at most 256 candidates and 32 MiB of logs, before filtering.
/// Supply a registered private directory, not a path from a client.
pub fn list(home: &Path, requested: &Grant, host: &impl Access) -> Result<Listing, Issue> {
    let scan = Scan::open(home, requested, host)?;
    let (listing, _) = scan.inspect(None)?;
    scan.check()?;
    Ok(listing)
}

struct Scan<'a> {
    host: &'a dyn Access,
    grant: Arc<Grant>,
    started: Instant,
    directory: SessionDirectory,
}

fn active(host: &dyn Access, grant: &Grant, started: Instant) -> Result<(), Issue> {
    if host.current() != Some(grant) {
        return Err(Error::Denied.into());
    }
    if host.stopped() {
        return Err(Issue::Cancelled);
    }
    if started.elapsed() >= Duration::from_secs(5) {
        return Err(Issue::TimedOut);
    }
    Ok(())
}

impl<'a> Scan<'a> {
    fn open(home: &Path, grant: &Grant, host: &'a dyn Access) -> Result<Self, Issue> {
        let started = Instant::now();
        active(host, grant, started)?;
        let directory = SessionDirectory::scan_checked(home, |root| {
            host.confirm(root) && active(host, grant, started).is_ok()
        });
        active(host, grant, started)?;
        Ok(Self {
            host,
            grant: Arc::new(grant.clone()),
            started,
            directory: directory?,
        })
    }

    fn check(&self) -> Result<(), Issue> {
        active(self.host, &self.grant, self.started)?;
        self.directory
            .check_source(|file| self.host.confirm(file))?;
        active(self.host, &self.grant, self.started)
    }

    // H04 merges marker/log by id, verifies filename == binding.session,
    // and has exactly one canonical directory. No title or alias lookup.
    fn inspect(
        &self,
        selected: Option<&str>,
    ) -> Result<(Listing, Option<ResumeSelection<'_>>), Issue> {
        let mut left = SessionDirectory::LOG_BUDGET;
        let mut listing = Listing {
            rows: Vec::new(),
            gaps: Vec::new(),
        };
        let mut queue = None;
        for (index, id) in self.directory.ids().iter().enumerate() {
            if index == SessionDirectory::MAX_CANDIDATES || left == 0 {
                listing.gaps.push(Error::Capacity);
                break;
            }
            let pinned = self.visit(id, selected == Some(id), &mut left, &mut listing)?;
            queue = queue.or(pinned);
        }
        if !listing.gaps.is_empty() {
            for row in &mut listing.rows {
                row.complete = false;
            }
        }
        Ok((listing, queue))
    }

    fn visit(
        &self,
        id: &str,
        selected: bool,
        left: &mut usize,
        listing: &mut Listing,
    ) -> Result<Option<ResumeSelection<'_>>, Issue> {
        self.check()?;
        let observed = self.directory.observe(id, left, selected);
        self.check()?;
        match observed {
            Ok(Some(item)) => {
                if let Some(row) = self.visible(item.summary, selected) {
                    listing.rows.push(row);
                    return Ok(item.queue);
                }
            }
            Ok(None) => (),
            Err(error) => listing.gaps.push(error),
        }
        Ok(None)
    }

    fn visible(&self, summary: SessionSummary, selected: bool) -> Option<Row> {
        let binding = summary.binding();
        if binding.product != self.grant.product || binding.workspace != self.grant.project {
            return None;
        }
        let visibility = self.host.visibility(binding);
        // An exact recheck must distinguish withdrawn visibility from
        // disappearance. The internal row can only fail Row::check.
        (selected || visibility != Visibility::Hidden).then(|| Row {
            grant: self.grant.clone(),
            summary,
            visibility,
            complete: true,
        })
    }
}
