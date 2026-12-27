use super::*;
use crate::harness::{
    Action, SessionSnapshot,
    inputs::{Change, View},
};

/// Only the approved local user texts at the selected version. Do not retain
/// across actions. Authorize and preview anew for each external request.
pub struct Preview(Vec<(u64, String)>);

impl Preview {
    pub fn inputs(&self) -> impl DoubleEndedIterator<Item = (u64, &str)> {
        self.0.iter().map(|(i, text)| (*i, text.as_str()))
    }
}

impl Row {
    /// Recheck the original selection and return eligible inputs in log order.
    /// If there are committed references, supply the exact trusted queue head.
    pub fn preview(
        &self,
        home: &Path,
        host: &impl Access,
        selected: &str,
        known: Option<&Checkpoint>,
    ) -> Result<Preview, Issue> {
        if host.current() != Some(self.grant()) {
            return Err(Error::Denied.into());
        }
        if selected != self.id() {
            return Err(Error::Stale.into());
        }
        self.check()?;
        let scan = Scan::open(home, self.grant(), host)?;
        scan.read(self, known)
    }
}

impl Scan<'_> {
    fn read(&self, original: &Row, known: Option<&Checkpoint>) -> Result<Preview, Issue> {
        let (list, queue) = self.inspect(Some(original.id()))?;
        let fresh = list.recheck(original)?;
        self.check()?;
        let result = match queue {
            Some(selection) => self.queued(selection, known),
            None => self.plain(&fresh.summary),
        };
        self.check()?;
        result
    }
}

impl Listing {
    pub(super) fn recheck(&self, original: &Row) -> Result<&Row, Issue> {
        if !self.gaps.is_empty() {
            return Err(Issue::Incomplete);
        }
        let fresh = self
            .rows
            .iter()
            .find(|row| row.id() == original.id())
            .ok_or(Error::Stale)?;
        fresh.check()?;
        if !fresh.summary.same_version(&original.summary) {
            return Err(Error::Stale.into());
        }
        Ok(fresh)
    }
}

impl Scan<'_> {
    fn queued(
        &self,
        selection: ResumeSelection<'_>,
        known: Option<&Checkpoint>,
    ) -> Result<Preview, Issue> {
        let head = known.ok_or(Issue::Incomplete)?;
        let queue = selection.preview_inputs(head)?;
        self.check()?;
        if queue.checkpoint() != *head {
            return Err(Error::Stale.into());
        }
        self.collect(selection.snapshot(), Some(&queue))
    }
    fn plain(&self, summary: &SessionSummary) -> Result<Preview, Issue> {
        let snapshot = self.directory.preview(summary)?;
        self.check()?;
        self.collect(&snapshot, None)
    }

    fn allowed(
        &self,
        binding: &Binding,
        entry: &Entry,
        request: Option<&Request>,
    ) -> Result<bool, Issue> {
        active(self.host, &self.grant, self.started)?;
        self.host
            .include(binding, entry, request)
            .ok_or(Issue::Incomplete)
    }

    fn collect(&self, history: &SessionSnapshot, queue: Option<&View>) -> Result<Preview, Issue> {
        let mut submitted = queue.into_iter().flat_map(View::committed);
        let mut approved = Vec::new();
        for entry in history.since(0)? {
            let (text, request) = match &entry.action {
                Action::Begin { prompt } => (prompt.as_str(), None),
                Action::Input(_) => {
                    let (text, request) = submitted_text(submitted.next(), entry.sequence)?;
                    (text, Some(request))
                }
                _ => continue,
            };
            if self.allowed(history.binding(), entry, request)? {
                approved.push((entry.sequence, text.to_owned()));
            }
        }
        Ok(Preview(approved))
    }
}

fn submitted_text(
    next: Option<(u64, &crate::harness::inputs::Record)>,
    sequence: u64,
) -> Result<(&str, &Request), Issue> {
    let (_, record) = next
        .filter(|(seq, _)| *seq == sequence)
        .ok_or(Issue::Incomplete)?;
    let Change::Submit { text, .. } = &record.request.change else {
        return Err(Issue::Incomplete);
    };
    Ok((text, &record.request))
}
