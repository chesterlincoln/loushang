//! Bind a trusted, static product to one local session writer.
//!
//! Hold the original executor's recovery handle outside this service. Wait for
//! [Managed::start] to return before changing the selection. Never return to
//! a bare [Run] on failure. See docs/design/harness/37-managed.md.
mod product;
use super::governance::approval::{Answer, Review, Right};
use super::{
    Binding, Entry, ExecutionRecovery, Session, State,
    governance::{Interaction, Product, Recording, Run, Start, Turn},
    tools::{self, Change, Registration, Selection, View},
};
use crate::{agent::Failure, ai::Model};
use product::Inventory;
use std::{cell::Cell, fmt, time::Duration};

/// Exact scope to check against the original principal and control generation.
pub enum Access<'a> {
    /// Validate the route and the complete default profile.
    Bind(&'a Model, &'a [&'a str]),
    /// Includes all registered and denied names, sources and user overrides.
    Read,
    /// 授予停用旧表的权力。提交新表还须同时持有 Read。
    Publish(&'a [Registration]),
    /// Check named scopes separately from full replacement or reset.
    Edit(&'a Change<'a>),
    /// Require a recorder here if unrecorded sampling is forbidden.
    Run { recorded: bool },
}

/// Trusted host for one root, actor, immutable executor and controller binding.
/// Keep checks synchronous, local and bounded. Verify before delivery inside
/// callbacks. Latch loss of overall authority in [Interaction::verify].
pub trait Control: Interaction {
    /// Deny by default. Registration alone cannot grant any of these rights.
    fn permits(&self, session: &Binding, action: Access<'_>) -> bool;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// An error from the session writer or identity allocation.
    Session(super::Error),
    /// The requested change was invalid or used a stale view.
    Choice(tools::Error),
    /// Check the original log before retrying a failed request.
    Run(Failure),
    /// Registration, product, model or recorder mismatch.
    Mismatch,
    /// Publish a verified inventory before starting.
    Suspended,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Session(error) => error.fmt(f),
            Self::Choice(error) => error.fmt(f),
            Self::Run(error) => write!(f, "工具会话未能继续 ({error:?})，请核对原状态"),
            Self::Mismatch => f.write_str("工具、产品、模型或记录配置不匹配"),
            Self::Suspended => f.write_str("工具已停用，请核实并重新发布"),
        }
    }
}
impl std::error::Error for Error {}

type Result<T> = std::result::Result<T, Error>;

// 还要在 Run 内复核同一宿主。拒绝后即使外部恢复也不恢复这次交付。
struct Gate<'a> {
    host: &'a mut dyn Control,
    binding: Binding,
    recorded: bool,
    revoked: Cell<bool>,
}
impl Gate<'_> {
    fn check(&self, access: Access<'_>) -> std::result::Result<(), Failure> {
        if self.revoked.get() {
            return Err(Failure::Policy);
        }
        if let Err(e) = self.host.verify() {
            self.revoked.set(true);
            return Err(e);
        }
        self.host
            .permits(&self.binding, access)
            .then_some(())
            .ok_or(Failure::Policy)
    }
}

#[async_trait::async_trait]
impl Interaction for Gate<'_> {
    fn verify(&self) -> std::result::Result<(), Failure> {
        self.check(Access::Run {
            recorded: self.recorded,
        })
        .inspect_err(|_| self.revoked.set(true))
    }
    fn committed(&mut self, entry: &Entry) {
        self.host.committed(entry)
    }
    fn text(&mut self, text: &str) {
        self.host.text(text)
    }
    fn notice(&mut self, text: &str) {
        self.host.notice(text)
    }
    fn permits_review(&self, right: Right) -> bool {
        self.host.permits_review(right)
    }
    async fn review(&mut self, item: Review<'_>) -> Option<Answer> {
        self.host.review(item).await
    }
    async fn approve(&mut self, entry: &Entry) -> Option<bool> {
        self.host.approve(entry).await
    }
}

/// published 表示本写者尚保有一次有效发布，实际启动仍需复核。
pub struct Status {
    pub selection: View,
    pub published: bool,
}

/// Exclusive local session owner. Dropping it releases the writer and product.
/// The next binding starts suspended, without implicit restoration of intent.
pub struct Managed<'a> {
    session: Session,
    gate: Gate<'a>,
    product: &'a mut dyn Product,
    model: Model,
    selection: Selection,
    instance: String,
    published: Option<Inventory>,
}

impl<'a> Managed<'a> {
    /// Consume an idle disk writer without a previous recovery registration.
    /// Keep the returned recovery handle with the original executor. Losing
    /// that handle may leave an approved job permanently unresolved.
    pub fn bind(
        mut session: Session,
        product: &'a mut dyn Product,
        host: &'a mut dyn Control,
        model: Model,
        defaults: &[&str],
    ) -> Result<(Self, ExecutionRecovery)> {
        let gate = Gate {
            host,
            binding: session.binding().clone(),
            recorded: false,
            revoked: Cell::new(false),
        };
        gate.check(Access::Bind(&model, defaults))
            .map_err(Error::Run)?;
        if session.binding().model != model.id().to_string() {
            return Err(Error::Mismatch);
        }
        let selection = Selection::new(defaults).map_err(Error::Choice)?;
        let instance = super::identity::allocate()
            .map_err(Error::Session)?
            .to_string();
        let recovery = session.execution_recovery().map_err(Error::Session)?;
        Ok((
            Self {
                session,
                gate,
                product,
                model,
                selection,
                instance,
                published: None,
            },
            recovery,
        ))
    }

    fn authorize(&mut self, access: Access<'_>) -> Result<()> {
        self.session.verify_owner().map_err(Error::Session)?;
        self.gate.check(access).map_err(Error::Run)?;
        if self.session.state() != &State::Idle {
            return Err(Error::Session(super::Error::State));
        }
        Ok(())
    }

    /// 即使挂起，也允许有权者读取上一份意图并据此重发。
    pub fn status(&mut self) -> Result<Status> {
        self.authorize(Access::Read)?;
        Ok(Status {
            selection: self.selection.view(),
            published: self.published.is_some(),
        })
    }

    /// Change intent only. A suspended publication stays suspended.
    pub fn edit(&mut self, expected: &View, change: Change<'_>) -> Result<View> {
        self.authorize(Access::Edit(&change))?;
        self.gate.check(Access::Read).map_err(Error::Run)?;
        self.selection.edit(expected, change).map_err(Error::Choice)
    }

    /// 首次 Publish 获准即停用。Policy 无法说明是否已停用，须重获 Read 后查 status。
    pub fn publish(&mut self, expected: &View, rows: &[Registration]) -> Result<View> {
        self.authorize(Access::Publish(rows))?;
        self.published = None;
        self.gate.check(Access::Read).map_err(Error::Run)?;
        self.selection.check(expected).map_err(Error::Choice)?;
        let inventory = Inventory::capture(self.product, rows)?;
        self.authorize(Access::Publish(rows))?;
        self.gate.check(Access::Read).map_err(Error::Run)?;
        let next = self
            .selection
            .publish(expected, rows)
            .map_err(Error::Choice)?;
        self.published = Some(inventory);
        Ok(next)
    }

    fn admit(&mut self, expected: &View, turn: &Turn, recorded: bool) -> Result<()> {
        self.gate.recorded = recorded;
        self.authorize(Access::Run { recorded })?;
        self.selection.check(expected).map_err(Error::Choice)?;
        if self.model != turn.model || turn.options.recorder.is_some() {
            return Err(Error::Mismatch);
        }
        if self
            .published
            .as_ref()
            .is_some_and(|i| !i.current(self.product))
        {
            self.published = None;
            return Err(Error::Mismatch);
        }
        Ok(())
    }

    /// Only use a host-authorized Turn (including adapter, history and route).
    /// Supply a recording policy here, never a recorder inside the Turn.
    /// Cancel with the turn token and await cleanup on a dedicated worker.
    /// Inspect the report even on success. A replay never grants authority.
    pub async fn start(
        &mut self,
        expected: &View,
        op: &str,
        prompt: &str,
        turn: Turn,
        recording: Option<&mut dyn Recording>,
    ) -> Result<Start> {
        self.admit(expected, &turn, recording.is_some())?;
        let inventory = self.published.as_ref().ok_or(Error::Suspended)?;
        let mut bound = inventory.project(self.product, expected, &self.instance)?;
        let mut run = Run {
            session: &mut self.session,
            product: &mut bound,
            ui: &mut self.gate,
            approval_timeout: Duration::from_secs(15),
        };
        let result = match recording {
            Some(recorder) => run.start_recorded(op, prompt, turn, recorder).await,
            None => run.start(op, prompt, turn).await,
        };
        if bound.invalidated() {
            self.published = None;
        }
        result.map_err(Error::Run)
    }
}
