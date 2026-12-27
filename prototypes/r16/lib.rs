//! 一份开馆公告。只有宿主能查看两侧记录、核准版本和发起交接。
mod offline;
mod work;

use loushang::{
    agent::{self, Exit, Limits, Report},
    ai::{Cancellation, Context, Message},
};
pub use offline::Reviewer;
use work::{Session, Task, Worker};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edition {
    pub version: u8,
    pub hour: u8,
}

pub enum Request {
    Draft { hour: u8, private: String },
    Check(u8),
    Revise(u8),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Order,
    Version,
    InvalidHour,
    Exhausted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Draft,
    Check,
    Revise,
    Finished,
    Blocked,
}

pub struct Desk {
    author: Session,
    reader: Session,
    next: Next,
    remaining: Option<Limits>,
}

impl Desk {
    pub fn new(limits: Limits, reviewer: Reviewer) -> Self {
        Self {
            author: Session::default(),
            reader: Session::review(reviewer),
            next: Next::Draft,
            remaining: Some(limits),
        }
    }

    pub fn next_step(&self) -> Next {
        self.next
    }
    pub fn remaining(&self) -> Option<Limits> {
        self.remaining
    }
    pub fn saved(&self) -> Option<Edition> {
        self.author.record
    }
    pub fn schedule(&self) -> Option<Edition> {
        self.reader.record
    }

    // 原型探针，仅供拥有者核对实际准备的全部输入和发送次数。
    pub fn author_trace(&self) -> (&[Context], usize) {
        self.author.trace()
    }
    pub fn reader_trace(&self) -> (&[Context], usize) {
        self.reader.trace()
    }

    fn accept(&self, request: Request) -> Result<(Task, String), Refusal> {
        match (self.next, request) {
            (Next::Draft, Request::Draft { hour, private }) => {
                if hour >= 24 {
                    return Err(Refusal::InvalidHour);
                }
                Ok((Task::Save(Edition { version: 1, hour }), private))
            }
            (Next::Check, Request::Check(version)) => {
                let draft = self.current(version)?;
                Ok((
                    Task::Compare(draft),
                    format!("核对第{version}版，周一{}点开馆", draft.hour),
                ))
            }
            (Next::Revise, Request::Revise(version)) => {
                self.current(version)?;
                let change = self
                    .schedule()
                    .filter(|c| c.version == version)
                    .ok_or(Refusal::Version)?;
                Ok((
                    Task::Save(Edition {
                        version: 2,
                        hour: change.hour,
                    }),
                    format!("退回第{version}版，周一应为{}点", change.hour),
                ))
            }
            _ => Err(Refusal::Order),
        }
    }

    fn current(&self, version: u8) -> Result<Edition, Refusal> {
        self.saved()
            .filter(|v| v.version == version)
            .ok_or(Refusal::Version)
    }

    pub async fn submit(
        &mut self,
        request: Request,
        cancel: Cancellation,
    ) -> Result<Report, Refusal> {
        let (task, input) = self.accept(request)?;
        let limits = self
            .remaining
            .filter(|l| l.turns > 0 && l.tools > 0)
            .ok_or(Refusal::Exhausted)?;
        // 独占额度，宿主若丢失驱动报告，保持封锁。
        self.remaining = None;
        self.next = Next::Blocked;
        let session = match task {
            Task::Save(_) => &mut self.author,
            Task::Compare(_) => &mut self.reader,
        };
        session.history.push(Message::User(input));
        let mut worker = Worker { task, session };
        let report = agent::run(&mut worker, limits, cancel).await;
        self.remaining = Some(Limits {
            turns: limits.turns - report.turns,
            tools: limits.tools - report.tools,
        });
        if report.exit == Exit::Complete {
            self.next = worker.successor();
        }
        Ok(report)
    }
}
