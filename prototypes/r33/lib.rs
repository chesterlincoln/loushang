//! 受信本地宿主。控制端只拿 Ticket，审批和执行不会经它取得写者。
#![forbid(unsafe_code)]
mod job;
mod ports;
pub use job::Executor;

use loushang::{
    agent::Failure,
    hosting::{Error, WorkspaceRoots},
};
use std::{
    path::Path,
    sync::{Arc, Mutex, MutexGuard},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    Editor,
    Deputy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Archive,
    Review,
    RefuseOnly,
}

#[derive(Clone)]
pub struct Ticket(Arc<Actor>);

struct Policy {
    current: Option<(Ticket, Scope)>,
    busy: bool,
    closing: bool,
}

impl Policy {
    fn scope(&self, ticket: &Ticket) -> Option<Scope> {
        let (current, scope) = self.current.as_ref()?;
        Arc::ptr_eq(&ticket.0, &current.0).then_some(*scope)
    }
    fn access(&self, actor: Actor, ticket: &Ticket) -> Result<Scope, Failure> {
        if *ticket.0 != actor {
            return Err(Failure::Policy);
        }
        self.scope(ticket).ok_or(Failure::Policy)
    }
    fn issue(&mut self, actor: Actor, scope: Scope) -> Ticket {
        let ticket = Ticket(Arc::new(actor));
        self.current = Some((ticket.clone(), scope));
        ticket
    }
}

struct Site {
    roots: WorkspaceRoots,
    policy: Arc<Mutex<Policy>>,
}

impl Site {
    fn lock(&self) -> Result<MutexGuard<'_, Policy>, Failure> {
        self.policy.lock().map_err(|_| Failure::Policy)
    }
    fn checked(&self) -> Result<MutexGuard<'_, Policy>, Failure> {
        let policy = self.lock()?;
        if policy.closing {
            return Err(Failure::Policy);
        }
        self.roots.verify().map_err(|_| Failure::Policy)?;
        Ok(policy)
    }
    fn access(&self, actor: Actor, ticket: &Ticket) -> Result<Scope, Failure> {
        self.checked()?.access(actor, ticket)
    }
}

struct Shutdown(std::sync::Weak<Mutex<Policy>>);
impl Drop for Shutdown {
    fn drop(&mut self) {
        self.stop()
    }
}
impl Shutdown {
    fn stop(&self) {
        if let Some(policy) = self.0.upgrade()
            && let Ok(mut state) = policy.lock()
        {
            state.closing = true;
            state.current = None;
        }
    }
}
pub struct Control(Site, Shutdown);
impl Control {
    /// 受信宿主按原登记重开。此演示要求私有区从未开始过任务。
    pub fn open(
        project: &Path,
        state: &Path,
        stamp: &str,
    ) -> Result<(Self, Executor), Box<dyn std::error::Error>> {
        let roots = WorkspaceRoots::reopen(project, state, &[], stamp)?;
        let policy = Arc::new(Mutex::new(Policy {
            current: None,
            busy: false,
            closing: false,
        }));
        let executor = Executor::open(
            Site {
                roots: roots.clone(),
                policy: policy.clone(),
            },
            state,
        )?;
        let guard = Shutdown(Arc::downgrade(&policy));
        Ok((Self(Site { roots, policy }, guard), executor))
    }

    pub fn grant(&mut self, actor: Actor, scope: Scope) -> Result<Ticket, Failure> {
        let mut book = self.0.checked()?;
        if book.current.is_some() {
            return Err(Failure::Policy);
        }
        Ok(book.issue(actor, scope))
    }

    pub fn query(&self, actor: Actor, ticket: &Ticket) -> Result<Scope, Failure> {
        self.0.access(actor, ticket)
    }

    pub fn takeover(
        &mut self,
        previous: &Ticket,
        actor: Actor,
        scope: Scope,
    ) -> Result<Ticket, Failure> {
        let mut book = self.0.checked()?;
        book.scope(previous).ok_or(Failure::Policy)?;
        Ok(book.issue(actor, scope))
    }

    pub fn withdraw_read(&mut self, ticket: &Ticket) -> Result<(), Failure> {
        let mut book = self.0.checked()?;
        book.scope(ticket).ok_or(Failure::Policy)?;
        book.current = Some((ticket.clone(), Scope::RefuseOnly));
        Ok(())
    }

    pub fn revoke(&mut self, ticket: &Ticket) -> Result<bool, Failure> {
        let mut book = self.0.lock()?;
        if book.scope(ticket).is_none() {
            return Ok(false);
        }
        book.current = None;
        Ok(true)
    }

    pub fn idle(&self) -> bool {
        self.0.lock().is_ok_and(|book| !book.busy)
    }

    /// 先收回控制权，等原执行者结清并释放会话后再试。
    pub fn release(mut self) -> Result<(), (Error, Self)> {
        self.1.stop();
        if !self.idle() || Arc::strong_count(&self.0.policy) != 1 {
            return Err((Error::Busy, self));
        }
        match self.0.roots.try_release() {
            Ok(()) => Ok(()),
            Err((error, roots)) => {
                self.0.roots = roots;
                Err((error, self))
            }
        }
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
