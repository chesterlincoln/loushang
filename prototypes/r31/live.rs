//! 在独立 SDK 中试接真实会话。Trial 只是原型夹具，不增加第二个执行循环。
use super::{
    Action, Session, State,
    governance::{Interaction, Outcome, Product, Request, Run, Start, Turn, call_key},
    tools::{Change, Error, Registration, Selection, View},
    work::Work,
};
use crate::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
};
use std::time::Duration;

pub struct Trial<'a> {
    session: Session,
    product: &'a mut dyn Product,
    selected: Selection,
    incarnation: String,
    published: Option<(String, Vec<Tool>)>,
}

impl<'a> Trial<'a> {
    pub fn bind(
        mut session: Session,
        product: &'a mut dyn Product,
        defaults: &[&str],
    ) -> Result<Self, Error> {
        session.verify_owner().map_err(|_| Error::Stale)?;
        if session.state() != &State::Idle {
            return Err(Error::Invalid);
        }
        let incarnation = super::identity::allocate()
            .map_err(|_| Error::Stale)?
            .to_string();
        Ok(Self {
            session,
            product,
            selected: Selection::new(defaults)?,
            incarnation,
            published: None,
        })
    }

    pub fn view(&self) -> View {
        self.selected.view()
    }
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn edit(&mut self, view: &View, change: Change<'_>) -> Result<View, Error> {
        self.session.verify_owner().map_err(|_| Error::Stale)?;
        self.selected.edit(view, change)
    }

    pub fn publish(&mut self, view: &View, rows: &[Registration]) -> Result<View, Error> {
        self.session.verify_owner().map_err(|_| Error::Stale)?;
        let revision = self.product.revision();
        let table = self.product.tools();
        if revision.is_empty()
            || revision != self.product.revision()
            || !table
                .iter()
                .map(|t| &t.name)
                .eq(rows.iter().map(|r| &r.name))
        {
            return Err(Error::Invalid);
        }
        let current = self.selected.publish(view, rows)?;
        self.published = Some((revision, table));
        Ok(current)
    }

    // 独占会话，整个 Run 只借用这次冻结的表和执行者。
    fn prepare(&mut self) -> Result<(&mut Session, Bound<'_>), Failure> {
        let (revision, table) = self.published.as_ref().ok_or(Failure::Policy)?;
        let view = self.view();
        let tools = view
            .active()
            .into_iter()
            .map(|name| {
                table
                    .iter()
                    .find(|t| t.name == name)
                    .cloned()
                    .ok_or(Failure::Policy)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let bound = Bound {
            inner: self.product,
            revision,
            table,
            tools,
            stamp: format!("r31/{}/{}/{}", self.incarnation, view.revision(), revision),
        };
        if !bound.current() {
            return Err(Failure::Policy);
        }
        Ok((&mut self.session, bound))
    }

    /// 仅为重放 G02 的已提交调用。正常使用 start。
    pub fn stage_for_probe(&mut self, call: &ToolCall) -> Result<String, Failure> {
        let (session, bound) = self.prepare()?;
        let key = call_key(&bound, call).ok_or(Failure::Policy)?;
        session
            .apply(
                "ask",
                Action::Begin {
                    prompt: "record".into(),
                },
            )
            .map_err(|_| Failure::Storage)?;
        session
            .apply(
                "reply",
                Action::Assistant {
                    text: String::new(),
                    calls: vec![key.clone()],
                },
            )
            .map_err(|_| Failure::Storage)?;
        Ok(key)
    }

    pub async fn handle(
        &mut self,
        call: &ToolCall,
        ui: &mut dyn Interaction,
        token: &Cancellation,
    ) -> Result<Outcome, Failure> {
        let (session, mut product) = self.prepare()?;
        Run {
            session,
            product: &mut product,
            ui,
            approval_timeout: Duration::from_secs(15),
        }
        .handle(call, token)
        .await
    }

    pub async fn start(
        &mut self,
        op: &str,
        prompt: &str,
        turn: Turn,
        ui: &mut dyn Interaction,
    ) -> Result<Start, Failure> {
        let (session, mut product) = self.prepare()?;
        Run {
            session,
            product: &mut product,
            ui,
            approval_timeout: Duration::from_secs(15),
        }
        .start(op, prompt, turn)
        .await
    }
}

struct Bound<'a> {
    inner: &'a mut dyn Product,
    revision: &'a str,
    table: &'a [Tool],
    tools: Vec<Tool>,
    stamp: String,
}

impl Bound<'_> {
    fn current(&self) -> bool {
        self.revision == self.inner.revision() && self.table == self.inner.tools()
    }

    fn accepts(&self, call: &ToolCall) -> bool {
        self.tools.iter().any(|t| t.name == call.name) && self.current()
    }
}

#[async_trait::async_trait]
impl Product for Bound<'_> {
    fn instructions(&self) -> String {
        self.inner.instructions()
    }
    fn work(&self, s: &Session) -> Work {
        self.inner.work(s)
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
    fn inspect(&self, call: &ToolCall) -> Request {
        if !self.accepts(call) {
            return Request::Observed(denied());
        }
        self.inner.inspect(call)
    }
    async fn perform(
        &mut self,
        call: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if cancel.is_cancelled() || !self.accepts(call) {
            return Ok(denied());
        }
        self.inner.perform(call, version, cancel).await
    }
}

fn denied() -> Outcome {
    Outcome {
        failed: true,
        content: "工具已失效，未执行".into(),
    }
}
