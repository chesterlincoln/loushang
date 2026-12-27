//! 独立 Agent 消费程序。根模块演示一次只读查询，子模块演示多项查询及回收。
pub mod audit;
pub mod budget;
mod offline;
pub mod roles;
pub mod shift;
pub use offline::{Mode, Probe};

use loushang::{
    agent::{Control, Failure, Host, Sample},
    ai::{Cancellation, Context, Message, Reply, ToolCall},
};

pub struct Notebook<'a> {
    pub log: &'a mut Context,
    pub io: &'a mut Probe,
}

#[async_trait::async_trait]
impl Host for Notebook<'_> {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.io.order.push("准备");
        if !matches!(
            self.log.messages.last(),
            Some(Message::User(_) | Message::Tool { .. })
        ) {
            return Err(Failure::Unresolved);
        }
        self.io.sample(self.log.clone())
    }

    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.io.admit()
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.io.before_store()?;
        for call in &reply.calls {
            if self.log.messages.iter().any(|m| {
                matches!(m, Message::Assistant(old)
                    if old.calls.iter().any(|c| c.id == call.id))
            }) {
                return Err(Failure::Duplicate);
            }
        }
        self.log.messages.push(reply.clone().into());
        Ok(())
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        self.io.order.push("工具");
        let Some(Message::Assistant(query)) = self.log.messages.last() else {
            return Err(Failure::Unresolved);
        };
        let count = self.io.read_stock(query, call, cancel)?;
        self.log.messages.push(Message::Tool {
            id: call.id.clone(),
            content: count.to_string(),
            failed: false,
        });
        Ok(Control::Continue)
    }
}

pub struct Ticket {
    task: String,
    query: Option<Reply>,
    count: Option<u16>,
    answer: Option<Reply>,
}

impl Ticket {
    pub fn new(task: &str) -> Self {
        Self {
            task: task.into(),
            query: None,
            count: None,
            answer: None,
        }
    }

    pub fn messages(&self) -> Vec<Message> {
        let mut history = vec![Message::User(self.task.clone())];
        if let Some(query) = &self.query {
            history.push(query.clone().into());
            if let (Some(count), [call]) = (self.count, query.calls.as_slice()) {
                history.push(Message::Tool {
                    id: call.id.clone(),
                    content: count.to_string(),
                    failed: false,
                });
            }
        }
        if let Some(answer) = &self.answer {
            history.push(answer.clone().into());
        }
        history
    }
}

pub struct Clerk<'a> {
    pub ticket: &'a mut Ticket,
    pub io: &'a mut Probe,
}

#[async_trait::async_trait]
impl Host for Clerk<'_> {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.io.order.push("准备");
        if self.ticket.answer.is_some()
            || self.ticket.query.is_some() != self.ticket.count.is_some()
        {
            return Err(Failure::Unresolved);
        }
        self.io.sample(Context {
            messages: self.ticket.messages(),
            ..Context::default()
        })
    }

    fn admit_sample(&mut self) -> Result<(), Failure> {
        self.io.admit()
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.io.before_store()?;
        match reply.calls.as_slice() {
            [] => self.ticket.answer = Some(reply.clone()),
            [_] if self.ticket.query.is_none() => self.ticket.query = Some(reply.clone()),
            _ => return Err(Failure::Policy),
        }
        Ok(())
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        self.io.order.push("工具");
        if self.ticket.count.is_some() {
            return Err(Failure::Duplicate);
        }
        let query = self.ticket.query.as_ref().ok_or(Failure::Unresolved)?;
        self.ticket.count = Some(self.io.read_stock(query, call, cancel)?);
        Ok(Control::Continue)
    }
}
