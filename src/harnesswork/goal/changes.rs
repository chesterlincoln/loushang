use super::{Candidate, Change, Error, Goal, LIMIT, Request, Route, Snapshot, Version, id};
use std::{collections::BTreeSet, sync::Arc};

pub(super) fn text(s: &str, n: usize) -> bool {
    s.len() <= n
        && !s.trim().is_empty()
        && !s
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n'))
}
pub(super) fn valid(request: &Request) -> bool {
    let mut seen = BTreeSet::new();
    text(&request.text, 8192)
        && (1..=LIMIT).contains(&request.requirements.len())
        && request.requirements.iter().all(|r| {
            id(&r.id) && text(&r.text, 2048) && text(&r.acceptance, 2048) && seen.insert(&r.id)
        })
}
impl Route {
    pub(super) fn valid(&self) -> bool {
        let mut steps = BTreeSet::new();
        let mut origins = BTreeSet::new();
        id(&self.method)
            && id(&self.source)
            && id(&self.context)
            && self.method_revision > 0
            && [self.limit, self.tasks.len(), self.origins.len()]
                .into_iter()
                .all(|n| (1..=LIMIT).contains(&n))
            && self.tasks.iter().all(|t| {
                id(&t.step.id)
                    && id(&t.step.role)
                    && text(&t.action, 2048)
                    && text(&t.evidence, 2048)
                    && steps.insert(&t.step.id)
            })
            && self
                .origins
                .iter()
                .all(|o| id(&o.store) && id(&o.session) && id(&o.branch) && origins.insert(o))
    }
}
impl Snapshot {
    pub(super) fn route(&self, current: &Route) -> Result<&Candidate, Error> {
        let Some(c) = self.candidate.as_deref() else {
            return Err(Error::Phase);
        };
        if &c.route != current {
            return Err(Error::Changed);
        }
        Ok(c)
    }
    fn propose(&mut self, route: &Route, selected: Vec<String>) {
        let selected_ids: BTreeSet<_> = selected.iter().collect();
        let remaining = self
            .request
            .requirements
            .iter()
            .filter(|r| !selected_ids.contains(&r.id))
            .map(|r| r.id.clone())
            .collect();
        self.candidate = Some(Arc::new(Candidate {
            number: self.version.sequence,
            revision: self.revision,
            route: route.clone(),
            selected,
            remaining,
        }));
        self.reviewer = None;
    }
}

impl Goal {
    /// 用操作所依据的版本编辑或确认当前候选。命令号与分配共用命名空间。
    /// 原命令、原版本、原参数可取回当时的结果，不能据此恢复过期的确认。
    pub fn edit(
        &mut self,
        command: &str,
        expected: &Version,
        change: Change,
    ) -> Result<Version, Error> {
        if let Some(old) = self.prior(command, expected)? {
            if old.change.as_deref() != Some(&change) {
                return Err(Error::Conflict);
            }
            return Ok(old.version.clone());
        }
        self.edit_current(command, expected, &change)
    }
    pub(super) fn edit_current(
        &mut self,
        command: &str,
        expected: &Version,
        change: &Change,
    ) -> Result<Version, Error> {
        if self.current().outcome.is_some()
            && !matches!(change, Change::Prepare { .. } | Change::Revise { .. })
        {
            return Err(Error::Phase);
        }
        let mut next = self.next(command);
        match change {
            Change::Prepare { route, reason } => {
                if !Arc::ptr_eq(&route.basis.owner, &expected.owner) {
                    return Err(Error::Foreign);
                }
                if &route.basis != expected {
                    return Err(Error::Stale);
                }
                if !text(reason, 2048) || !route.valid() {
                    return Err(Error::Invalid);
                }
                // 每次准备都检查同名方法，最近一次即为已见最高修订。
                if let Some(old) = self
                    .history
                    .iter()
                    .rev()
                    .filter_map(|s| s.candidate.as_ref().map(|c| &c.route))
                    .find(|old| old.method == route.method)
                    && (old.method_revision > route.method_revision
                        || (old.method_revision == route.method_revision
                            && (old.source != route.source || old.tasks != route.tasks)))
                {
                    return Err(Error::Changed);
                }
                let selected = next
                    .request
                    .requirements
                    .iter()
                    .take(route.limit)
                    .map(|r| r.id.clone())
                    .collect();
                next.propose(route, selected);
            }
            Change::Adjust {
                current,
                selected,
                reason,
            } => {
                let original = self.current().route(current)?;
                if !text(reason, 2048) || *selected == original.selected {
                    return Err(Error::Invalid);
                }
                let mut names = BTreeSet::new();
                if selected.is_empty()
                    || selected.len() > current.limit
                    || !selected.iter().all(|name| {
                        id(name)
                            && names.insert(name)
                            && next.request.requirements.iter().any(|r| &r.id == name)
                    })
                {
                    return Err(Error::Selection);
                }
                next.propose(current, selected.clone());
            }
            Change::Revise { request, reason } => {
                if !text(reason, 2048) || !valid(request) || request == next.request.as_ref() {
                    return Err(Error::Invalid);
                }
                let present: BTreeSet<_> =
                    next.request.requirements.iter().map(|r| &r.id).collect();
                let added: BTreeSet<_> = request
                    .requirements
                    .iter()
                    .map(|r| &r.id)
                    .filter(|id| !present.contains(id))
                    .collect();
                if !added.is_empty()
                    && self.history.iter().any(|old| {
                        old.request
                            .requirements
                            .iter()
                            .any(|r| added.contains(&r.id))
                    })
                {
                    return Err(Error::Invalid);
                }
                next.request = Arc::new(request.clone());
                next.revision += 1;
                next.candidate = None;
                next.reviewer = None;
            }
            Change::Confirm { current, reviewer } => {
                self.current().route(current)?;
                if !id(reviewer) {
                    return Err(Error::Invalid);
                }
                if next.reviewer.is_some() {
                    return Err(Error::Phase);
                }
                next.reviewer = Some(reviewer.clone());
            }
        }
        // 校验成功才归档，忽略来参嵌套 String、Vec 的闲置容量。
        next.change = Some(Arc::new(change.clone()));
        let result = next.version.clone();
        self.history.push(next);
        Ok(result)
    }
}
