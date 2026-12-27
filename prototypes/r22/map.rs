use super::*;
use crate::harness::{ForkPoint, SessionSnapshot};

#[derive(Debug, PartialEq, Eq)]
pub struct Branch<'a> {
    pub child: &'a str,
    pub parent: &'a str,
    pub revision: u64,
    pub copied: u64,
}

impl Listing {
    pub fn branches<'a>(
        &'a self,
        host: &impl Access,
        mut show: impl FnMut(&Binding, &Binding, &Branch<'_>) -> bool,
    ) -> Result<Vec<Branch<'a>>, Issue> {
        if !self.gaps.is_empty() {
            return Err(Issue::Incomplete);
        }
        let mut result = Vec::new();
        let start = Instant::now();
        for row in &self.rows {
            active(host, row.grant(), start)?;
            if let Some(parent) = self.parent(row)
                && let Some(edge) = row.edge(parent, host, &mut show)?
            {
                result.push(edge);
            }
            active(host, row.grant(), start)?;
        }
        Ok(result)
    }

    fn parent(&self, child: &Row) -> Option<&Row> {
        let (id, _, _) = child.summary.lineage.last()?;
        let i = self.rows.binary_search_by(|row| row.id().cmp(id)).ok()?;
        self.rows.get(i)
    }
}

impl Row {
    fn edge<'a>(
        &'a self,
        parent: &'a Row,
        host: &impl Access,
        show: &mut impl FnMut(&Binding, &Binding, &Branch<'_>) -> bool,
    ) -> Result<Option<Branch<'a>>, Issue> {
        let child = self.summary.binding();
        let source = parent.summary.binding();
        if host.visibility(child) == Visibility::Hidden
            || host.visibility(source) == Visibility::Hidden
        {
            return Ok(None);
        }
        let Some(((_, revision, copied), prior)) = self.summary.lineage.split_last() else {
            return Ok(None);
        };
        let edge = Branch {
            child: self.id(),
            parent: parent.id(),
            revision: *revision,
            copied: *copied,
        };
        if !show(child, source, &edge) {
            return Ok(None);
        }
        // 两绑定均已按同一授权过滤产品、工作区。
        if child.model != source.model
            || prior != parent.summary.lineage
            || parent.summary.revision() < *revision
        {
            return Err(Error::Stale.into());
        }
        Ok(Some(edge))
    }

    pub fn fork(
        &self,
        home: &Path,
        host: &impl Access,
        point: ForkPoint,
        id: &str,
        approve: impl FnOnce(&SessionSnapshot, ForkPoint, &str) -> bool,
    ) -> Result<(), Issue> {
        self.check()?;
        let scan = Scan::open(home, self.grant(), host)?;
        let (list, queued) = scan.inspect(Some(self.id()))?;
        let item = &list.recheck(self)?.summary;
        if queued.is_some() {
            return Err(Error::Version.into());
        }
        scan.publish(item, point, id, approve)
    }
}

impl Scan<'_> {
    fn publish(
        &self,
        item: &SessionSummary,
        point: ForkPoint,
        id: &str,
        approve: impl FnOnce(&SessionSnapshot, ForkPoint, &str) -> bool,
    ) -> Result<(), Issue> {
        let view = self.directory.preview(item)?;
        self.check()?;
        if !approve(&view, point, id) {
            return Err(Error::Denied.into());
        }
        drop(view);
        if self.host.visibility(item.binding()) != Visibility::Inputs {
            return Err(Error::Denied.into());
        }
        self.check()?;
        self.directory.fork_visible(item, point, id)?;
        Ok(())
    }
}
