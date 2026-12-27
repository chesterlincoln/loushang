//! 受信本地宿主。控制端只拿 Ticket，审批和执行不会经它取得写者。
#![forbid(unsafe_code)]
mod job;
mod ports;
pub use job::Executor;

use loushang::{
    agent::Failure,
    hosting::{Error, WorkspaceRoots},
};
use std::{path::Path, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    Editor,
    Deputy,
}

use loushang::harness::governance::control::{Controller, ExecutionGate, bind};
pub use loushang::harness::governance::control::{Scope, Ticket};

struct Site {
    roots: Arc<WorkspaceRoots>,
    gate: ExecutionGate,
}

pub struct Control {
    roots: Arc<WorkspaceRoots>,
    issuer: Controller,
}

impl Control {
    /// 受信宿主按原登记重开。此演示要求私有区从未开始过任务。
    pub fn open(
        project: &Path,
        state: &Path,
        stamp: &str,
    ) -> Result<(Self, Executor), Box<dyn std::error::Error>> {
        let roots = Arc::new(WorkspaceRoots::reopen(project, state, &[], stamp)?);
        let original = Arc::downgrade(&roots);
        let (issuer, gate) = bind(move || original.upgrade().is_some_and(|r| r.verify().is_ok()));
        let executor = Executor::open(
            Site {
                roots: roots.clone(),
                gate,
            },
            state,
        )?;
        Ok((Self { roots, issuer }, executor))
    }

    pub fn grant(&mut self, actor: Actor, scope: Scope) -> Result<Ticket, Failure> {
        self.issuer.grant(actor as u64, scope)
    }

    pub fn query(&self, actor: Actor, ticket: &Ticket) -> Result<Scope, Failure> {
        self.issuer.query(actor as u64, ticket)
    }

    pub fn takeover(
        &mut self,
        previous: &Ticket,
        actor: Actor,
        scope: Scope,
    ) -> Result<Ticket, Failure> {
        self.issuer.takeover(previous, actor as u64, scope)
    }

    pub fn withdraw_read(&mut self, ticket: &Ticket) -> Result<(), Failure> {
        self.issuer.withdraw_read(ticket)
    }

    pub fn revoke(&mut self, ticket: &Ticket) -> Result<bool, Failure> {
        self.issuer.revoke(ticket)
    }

    pub fn idle(&self) -> bool {
        self.issuer.idle()
    }

    /// 先收回控制权，等原执行者结清并释放会话后再试。
    pub fn release(mut self) -> Result<(), (Error, Self)> {
        self.issuer.close();
        if !self.idle() {
            return Err((Error::Busy, self));
        }
        let roots = match Arc::try_unwrap(self.roots) {
            Ok(roots) => roots,
            Err(roots) => {
                return Err((
                    Error::Busy,
                    Self {
                        roots,
                        issuer: self.issuer,
                    },
                ));
            }
        };
        roots.try_release().map_err(|(error, roots)| {
            (
                error,
                Self {
                    roots: Arc::new(roots),
                    issuer: self.issuer,
                },
            )
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Point {
    Details,
    BeforeStart,
    Started,
}

/// 在确定的交付点切换控制，供进程内调用者验证竞争顺序。
pub(crate) type ActionAt<'a> = dyn FnMut(Point) + Send + 'a;
