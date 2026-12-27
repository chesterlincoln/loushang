//! 进程内受信宿主。只在隔离的 Harness 中装入。
use super::{
    Binding, Entry, ExecutionRecovery, Session, State,
    governance::{Interaction, Outcome, Product, Recording, Request, Run, Start, Turn},
    tools::{self, Change, Registration, Selection, View},
    work::Work,
};
use crate::{
    agent::Failure,
    ai::{Cancellation, Model, Tool, ToolCall},
};
use std::{cell::Cell, fmt, time::Duration};

pub enum Access<'a> {
    Bind(&'a Model, &'a [&'a str]),
    Read,
    /// 授予停用旧表的权力。提交新表还须同时持有 Read。
    Publish(&'a [Registration]),
    Edit(&'a Change<'a>),
    Run {
        recorded: bool,
    },
}

/// 原主体、控制代、产品和来源由宿主查证。回调交付前仍须独立复核。
pub trait Control: Interaction {
    fn permits(&self, session: &Binding, action: Access<'_>) -> bool;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Session(super::Error),
    Choice(tools::Error),
    Run(Failure),
    Mismatch,
    Suspended,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "工具会话失败 {self:?}")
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
    async fn approve(&mut self, entry: &Entry) -> Option<bool> {
        self.host.approve(entry).await
    }
}

/// published 表示本写者尚保有一次有效发布，实际启动仍需复核。
pub struct Status {
    pub selection: View,
    pub published: bool,
}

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

    // 即使挂起，也允许有权者读取上一份意图并据此重发。
    pub fn status(&mut self) -> Result<Status> {
        self.authorize(Access::Read)?;
        Ok(Status {
            selection: self.selection.view(),
            published: self.published.is_some(),
        })
    }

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

    /// 本地受信调用者提供已核准的 Turn；接管后从新视图开始。
    pub async fn start(
        &mut self,
        expected: &View,
        op: &str,
        prompt: &str,
        turn: Turn,
        recording: Option<&mut dyn Recording>,
    ) -> Result<Start> {
        self.gate.recorded = recording.is_some();
        self.authorize(Access::Run {
            recorded: self.gate.recorded,
        })?;
        self.selection.check(expected).map_err(Error::Choice)?;
        if self.model != turn.model || turn.options.recorder.is_some() {
            return Err(Error::Mismatch);
        }
        let inventory = self.published.as_ref().ok_or(Error::Suspended)?;
        if !inventory.current(self.product) {
            self.published = None;
            return Err(Error::Mismatch);
        }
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
        if bound.invalid.get() {
            self.published = None;
        }
        result.map_err(Error::Run)
    }
}

struct Inventory {
    revision: String,
    table: Vec<Tool>,
    instructions: String,
}
impl Inventory {
    fn capture(product: &dyn Product, rows: &[Registration]) -> Result<Self> {
        if rows.len() > 128 {
            return Err(Error::Choice(tools::Error::Limit));
        }
        let frozen = Self {
            revision: product.revision(),
            table: product.tools(),
            instructions: product.instructions(),
        };
        if frozen.revision.trim().is_empty()
            || !frozen
                .table
                .iter()
                .map(|t| &t.name)
                .eq(rows.iter().map(|r| &r.name))
            || !frozen.current(product)
        {
            return Err(Error::Mismatch);
        }
        Ok(frozen)
    }
    fn current(&self, p: &dyn Product) -> bool {
        self.revision == p.revision()
            && self.table == p.tools()
            && self.instructions == p.instructions()
            && self.revision == p.revision()
    }
    fn project<'a>(
        &'a self,
        product: &'a mut dyn Product,
        view: &View,
        instance: &str,
    ) -> Result<Bound<'a>> {
        let tools = view
            .active()
            .into_iter()
            .map(|name| {
                self.table
                    .iter()
                    .find(|t| t.name == name)
                    .cloned()
                    .ok_or(Error::Mismatch)
            })
            .collect::<Result<_>>()?;
        Ok(Bound {
            product,
            inventory: self,
            tools,
            stamp: format!("r31/{instance}/{}/{}", view.revision(), self.revision),
            invalid: Cell::new(false),
        })
    }
}

struct Bound<'a> {
    product: &'a mut dyn Product,
    inventory: &'a Inventory,
    tools: Vec<Tool>,
    stamp: String,
    invalid: Cell<bool>,
}

impl Bound<'_> {
    fn current(&self) -> bool {
        if !self.inventory.current(self.product) {
            self.invalid.set(true)
        }
        !self.invalid.get()
    }
    fn accepts(&self, call: &ToolCall) -> bool {
        self.tools.iter().any(|t| t.name == call.name) && self.current()
    }
}

fn denied() -> Outcome {
    Outcome {
        failed: true,
        content: "工具绑定失效，未交付".into(),
    }
}

#[async_trait::async_trait]
impl Product for Bound<'_> {
    fn work(&self, s: &Session) -> Work {
        self.product.work(s)
    }
    fn instructions(&self) -> String {
        self.inventory.instructions.clone()
    }
    fn tools(&self) -> Vec<Tool> {
        self.tools.clone()
    }
    fn revision(&self) -> String {
        if self.current() {
            self.stamp.clone()
        } else {
            String::new()
        }
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        if !self.accepts(c) {
            return Request::Observed(denied());
        }
        self.product.inspect(c)
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        v: &str,
        cancel: &Cancellation,
    ) -> std::result::Result<Outcome, Failure> {
        if !self.accepts(c) || cancel.is_cancelled() {
            return Ok(denied());
        }
        self.product.perform(c, v, cancel).await
    }
}
