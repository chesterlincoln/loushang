//! 索引只由已核实的顺序记录生成，永不独立落盘。
use super::{Attempt, Checkpoint, Error, Id, Origin, R, Sample};
use crate::{harness::model_input::archive::Archive, harnesswork::Scope};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct Index {
    origins: BTreeMap<Origin, Option<Id>>,
    pub(super) latest: BTreeMap<Id, usize>,
    sites: BTreeSet<Id>,
    calls: BTreeSet<String>,
    replies: BTreeSet<(Id, Vec<u8>)>,
}

impl Index {
    pub(super) fn new(origins: &[Origin]) -> Self {
        Self {
            origins: origins.iter().cloned().map(|o| (o, None)).collect(),
            ..Self::default()
        }
    }
    pub(super) fn owns(&self, source: Id) -> bool {
        self.latest.contains_key(&source)
    }

    pub(super) fn insert(&mut self, scope: &Scope, rows: &[Attempt], row: &Attempt) -> R<()> {
        self.check_source(scope, rows, row)?;
        if rows.last().is_some_and(|r| r.at.is_none()) {
            return Err(Error::Conflict);
        }
        let s = &row.sample;
        if row.number() == 1 {
            self.start(s, row.call_id())?;
        } else {
            check_retry(rows.last().ok_or(Error::Conflict)?, row)?;
        }
        self.latest.insert(s.source, rows.len());
        Ok(())
    }

    fn check_source(&self, scope: &Scope, rows: &[Attempt], row: &Attempt) -> R<()> {
        let s = &row.sample;
        if s.binding.product != scope.product || s.binding.workspace != scope.workspace {
            return Err(Error::Invalid);
        }
        let before = self.predecessor(rows, s)?;
        if row.before != before || row.at.is_some_and(|at| at.count != before.count + 1) {
            return Err(Error::Conflict);
        }
        Ok(())
    }

    fn predecessor(&self, rows: &[Attempt], s: &Sample) -> R<Checkpoint> {
        let allowed = self.origins.get(&s.origin).ok_or(Error::Invalid)?;
        match (allowed, self.latest.get(&s.source)) {
            (None, None) => Ok(Archive::new(s.source)
                .map_err(|_| Error::Invalid)?
                .checkpoint()),
            (Some(id), Some(&i)) if *id == s.source => rows[i].at.ok_or(Error::Conflict),
            _ => Err(Error::Conflict),
        }
    }

    fn start(&mut self, s: &Sample, call: &str) -> R<()> {
        let reply = (
            s.source,
            serde_json::to_vec(&s.reply).map_err(|_| Error::Invalid)?,
        );
        if self.sites.contains(&s.site.id())
            || self.calls.contains(call)
            || self.replies.contains(&reply)
        {
            return Err(Error::Conflict);
        }
        // 最后一项可能失败的检查完成，以下更新与主序列一起生效。
        self.origins.insert(s.origin.clone(), Some(s.source));
        self.sites.insert(s.site.id());
        self.calls.insert(call.into());
        self.replies.insert(reply);
        Ok(())
    }
}

fn check_retry(last: &Attempt, row: &Attempt) -> R<()> {
    if last.sample != row.sample
        || last.call_id() != row.call_id()
        || last.number() + 1 != row.number()
        || last.input.logical != row.input.logical
    {
        return Err(Error::Conflict);
    }
    Ok(())
}
