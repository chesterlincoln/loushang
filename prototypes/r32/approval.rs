//! 放进隔离 SDK 的治理子模块。只有已提交的提案进入这里。
use super::{Entry, Failure, Run, ToolCall, Window};
use crate::ai::Cancellation;
use std::sync::Arc;

#[derive(PartialEq, Eq)]
pub struct Impact {
    pub action: String,
    pub target: String,
    pub parameters: String,
    pub permissions: String,
    pub consequences: String,
}

impl Impact {
    pub(super) fn validate(&self) -> Result<(), Failure> {
        let fields = [
            &self.action,
            &self.target,
            &self.parameters,
            &self.permissions,
            &self.consequences,
        ];
        if fields
            .iter()
            .any(|s| s.len() > 256 * 1024 || s.trim().is_empty())
        {
            return Err(Failure::Policy);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Right {
    Preview,
    Read,
    Refuse,
    Approve,
}

pub struct Review<'a> {
    pub entry: &'a Entry,
    full: Option<(&'a ToolCall, &'a Impact)>,
    id: Arc<()>,
}

pub struct Details<'a> {
    pub tool: &'a str,
    pub arguments: &'a serde_json::Value,
    pub impact: &'a Impact,
    id: Arc<()>,
}

enum Step {
    Open,
    Decide(bool),
}

pub struct Answer(Arc<()>, Step);

impl Review<'_> {
    pub fn open(self) -> Answer {
        Answer(self.id, Step::Open)
    }

    pub fn refuse(self) -> Answer {
        Answer(self.id, Step::Decide(false))
    }

    pub fn details(&self) -> Option<Details<'_>> {
        self.full.map(|(call, impact)| Details {
            tool: &call.name,
            arguments: &call.arguments,
            impact,
            id: self.id.clone(),
        })
    }
}

impl Details<'_> {
    pub fn approve(self) -> Answer {
        Answer(self.id, Step::Decide(true))
    }
}

impl Run<'_> {
    fn permit(&self, right: Right) -> Result<(), Failure> {
        self.ui
            .permits_review(right)
            .then_some(())
            .ok_or(Failure::Policy)
    }

    pub(super) fn check_answer(&mut self, approve: bool, detailed: bool) -> Result<(), Failure> {
        if !detailed {
            return self.ui.verify();
        }
        self.check_writer()?;
        self.permit(Right::Preview)?;
        if approve {
            self.permit(Right::Read)?;
            self.permit(Right::Approve)
        } else {
            self.permit(Right::Refuse)
        }
    }

    pub(super) fn inspect_impact(
        &mut self,
        c: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Option<Impact>, Failure> {
        self.check_writer()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let impact = self.product.impact(c, version)?;
        if let Some(i) = &impact {
            i.validate()?;
        }
        Ok(impact)
    }

    fn before_delivery(
        &mut self,
        full: bool,
        window: &Window,
        cancel: &Cancellation,
    ) -> Result<(), Failure> {
        self.check_writer()?;
        self.permit(Right::Preview)?;
        if full {
            self.permit(Right::Read)?;
        }
        window.time(self)?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        Ok(())
    }

    pub(super) async fn review(
        &mut self,
        entry: &Entry,
        call: &ToolCall,
        impact: Option<&Impact>,
        window: &Window,
        cancel: &Cancellation,
    ) -> Result<Option<bool>, Failure> {
        let Some(impact) = impact else {
            return Ok(self.ui.approve(entry).await);
        };
        for full in [None, Some((call, impact))] {
            self.before_delivery(full.is_some(), window, cancel)?;
            let id = Arc::new(());
            let request = Review {
                entry,
                full,
                id: id.clone(),
            };
            let Some(Answer(origin, step)) = self.ui.review(request).await else {
                return Ok(None);
            };
            if !Arc::ptr_eq(&origin, &id) {
                return Err(Failure::Policy);
            }
            if let Step::Decide(allow) = step {
                self.check_answer(allow, true)?;
                return Ok(Some(allow));
            }
        }
        Err(Failure::Policy)
    }
}
