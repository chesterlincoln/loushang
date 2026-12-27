//! A trusted host owns the session and the execution port for the duration of a turn.
use super::{Action, Entry, Session, State};
use crate::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct Outcome {
    pub content: String,
    pub failed: bool,
}
pub enum Request {
    Observed(Outcome),
    Approval { summary: String, version: String },
}
#[async_trait::async_trait]
pub trait Product: Send {
    fn work(&self, _: &Session) -> super::work::Work {
        Default::default()
    }
    fn instructions(&self) -> String;
    fn tools(&self) -> Vec<Tool>;
    /// Includes the method revision and all active plugin generations.
    fn revision(&self) -> String;
    /// Only observations or an immutable proposal. Never start effects here.
    fn inspect(&self, call: &ToolCall) -> Request;
    /// Revalidate the same call, version and cancellation before starting.
    /// Wait for actual completion, including any cleanup.
    /// An uncertain outcome must be reported as Failure::Unresolved.
    async fn perform(
        &mut self,
        call: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure>;
}

#[async_trait::async_trait]
pub trait Interaction: Send {
    fn committed(&mut self, entry: &Entry);
    fn text(&mut self, delta: &str);
    fn notice(&mut self, reason: &str) {
        self.text(reason)
    }
    /// Called with the current committed proposal only. None means disconnect.
    async fn approve(&mut self, proposal: &Entry) -> Option<bool>;
}

fn now() -> Result<Duration, Failure> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Failure::Policy)
}

/// Stable identity for the exact validated request in this session.
/// The raw protocol ID alone never authorizes a tool.
pub fn call_key(p: &dyn Product, c: &ToolCall) -> Option<String> {
    let tool = p.tools().into_iter().find(|t| t.name == c.name)?;
    let revision = p.revision();
    if revision.is_empty() {
        return None;
    }
    let mut h = Sha256::new();
    for value in [
        &c.name,
        &c.arguments.to_string(),
        &revision,
        &tool.description,
        &tool.parameters.to_string(),
    ] {
        h.update((value.len() as u64).to_be_bytes());
        h.update(value.as_bytes())
    }
    Some(format!("{:x}.{:x}", Sha256::digest(&c.id), h.finalize()))
}
fn expected_call(entries: &[Entry]) -> Option<&String> {
    let mut offset = 0;
    for entry in entries.iter().rev() {
        match &entry.action {
            Action::Assistant { calls, .. } => {
                return calls.get(offset);
            }
            Action::Begin { .. } | Action::Finish { .. } | Action::Interrupt => break,
            Action::Observe { .. }
            | Action::Result { .. }
            | Action::Decide { approve: false, .. } => offset += 1,
            _ => {}
        }
    }
    None
}

struct Window {
    deadline: tokio::time::Instant,
    end: Duration,
}

impl Window {
    fn new(ttl: Duration) -> Result<Self, Failure> {
        if !(1..=3600).contains(&ttl.as_secs()) || ttl.subsec_nanos() != 0 {
            return Err(Failure::Policy);
        }
        Ok(Self {
            deadline: tokio::time::Instant::now() + ttl,
            end: now()? + ttl,
        })
    }

    fn expires(&self) -> u64 {
        self.end.as_secs() + u64::from(self.end.subsec_nanos() != 0)
    }

    fn time(&self, ui: &mut dyn Interaction) -> Result<u64, Failure> {
        let time = now()?;
        if time >= self.end || tokio::time::Instant::now() >= self.deadline {
            ui.notice("审批已过期，未执行，请重新申请");
            return Err(Failure::Policy);
        }
        Ok(time.as_secs())
    }
}

pub struct Run<'a> {
    pub session: &'a mut Session,
    pub product: &'a mut dyn Product,
    pub ui: &'a mut dyn Interaction,
    pub approval_timeout: Duration,
}
impl Run<'_> {
    pub(super) fn append(&mut self, a: Action) -> Result<u64, Failure> {
        let r = self
            .session
            .apply(&uuid::Uuid::new_v4().to_string(), a)
            .map_err(|_| Failure::Storage)?;
        let entry = self
            .session
            .since(r.sequence - 1)
            .ok()
            .and_then(|s| s.first())
            .ok_or(Failure::Storage)?;
        if !r.fresh
            || matches!(entry.action, Action::Decide { approve: true, .. })
                && !r.permits_execution()
        {
            return Err(Failure::Storage);
        }
        self.ui.committed(entry);
        Ok(r.sequence)
    }

    /// Drive one already committed call in the host, including a possible refusal.
    /// A positive decision can be durable even on failure. Reopen the original
    /// storage and investigate Unresolved. Never replay an effect from this log.
    /// Writer checks read the log synchronously. Run on a dedicated worker.
    pub async fn handle(
        &mut self,
        c: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        let key = call_key(self.product, c);
        let entries = self.session.since(0).map_err(|_| Failure::Storage)?;
        let expected = expected_call(entries);
        if self.session.state() != &State::Running {
            return Err(Failure::Policy);
        }
        let result = match (expected, key) {
            (Some(id), Some(key)) if *id == key => self.decide(c, key, cancel).await,
            (Some(id), _) if id.starts_with(&format!("{:x}.", Sha256::digest(&c.id))) => {
                self.ui.notice("调用或能力已变，请重新申请");
                Err(Failure::Policy)
            }
            _ => return Err(Failure::Policy),
        };
        if matches!(result, Err(Failure::Cancelled | Failure::Policy))
            && matches!(self.session.state(), State::Running | State::Pending(_))
        {
            self.finish_interrupted(cancel)?;
        }
        result
    }

    fn finish_interrupted(&mut self, cancel: &Cancellation) -> Result<(), Failure> {
        let reason = if cancel.is_cancelled() {
            "操作已取消"
        } else {
            "审批失效，请重新申请"
        };
        self.append(Action::Finish {
            success: false,
            reason: reason.into(),
        })?;
        Ok(())
    }

    pub(super) fn check_writer(&mut self) -> Result<(), Failure> {
        self.session.verify_owner().map_err(|_| Failure::Storage)
    }

    fn inspect(&mut self, c: &ToolCall, cancel: &Cancellation) -> Result<Request, Failure> {
        self.check_writer()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        Ok(self.product.inspect(c))
    }

    fn current_plan(
        &mut self,
        c: &ToolCall,
        call: &str,
        summary: &str,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        if call_key(self.product, c).as_deref() != Some(call) {
            return Ok(false);
        }
        Ok(matches!(
            self.inspect(c, cancel)?,
            Request::Approval { summary: s, version: v } if s == summary && v == version
        ))
    }

    async fn decide(
        &mut self,
        c: &ToolCall,
        call: String,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let (summary, version) = match self.inspect(c, cancel)? {
            Request::Observed(o) => {
                self.append(Action::Observe {
                    call,
                    content: o.content.clone(),
                    failed: o.failed,
                })?;
                return Ok(o);
            }
            Request::Approval { summary, version } => (summary, version),
        };
        if !self.authorize(c, &call, &summary, &version, cancel).await? {
            return Ok(Outcome {
                content: "用户拒绝了本次操作".into(),
                failed: true,
            });
        }
        self.execute_approved(c, call, &version, cancel).await
    }

    async fn authorize(
        &mut self,
        c: &ToolCall,
        call: &str,
        summary: &str,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        let window = Window::new(self.approval_timeout)?;
        let proposal = self.append(Action::Propose {
            call: call.into(),
            summary: summary.into(),
            version: version.into(),
            expires: window.expires(),
        })?;
        let approve = self.ask(proposal, &window, cancel).await?;
        if approve && !self.current_plan(c, call, summary, version, cancel)? {
            self.ui.notice("审批内容已变，未执行，请重新申请");
            return Err(Failure::Policy);
        }
        self.record_decision(proposal, approve, version, &window, cancel)?;
        Ok(approve)
    }

    fn record_decision(
        &mut self,
        proposal: u64,
        approve: bool,
        version: &str,
        window: &Window,
        cancel: &Cancellation,
    ) -> Result<(), Failure> {
        let time = window.time(self.ui)?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        self.append(Action::Decide {
            proposal,
            approve,
            version: version.into(),
            now: time,
        })?;
        Ok(())
    }

    async fn ask(
        &mut self,
        proposal: u64,
        window: &Window,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        self.check_writer()?;
        window.time(self.ui)?;
        let entry = self
            .session
            .since(proposal - 1)
            .map_err(|_| Failure::Storage)?
            .first()
            .ok_or(Failure::Storage)?;
        let decision = tokio::select! {biased;
            _=cancel.cancelled()=>return Err(Failure::Cancelled),
            d=tokio::time::timeout_at(window.deadline,self.ui.approve(entry))=>d.ok().flatten()
        };
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let Some(approve) = decision else {
            self.ui.notice("审批已超时或断开，未执行，请重新申请");
            return Err(Failure::Policy);
        };
        Ok(approve)
    }

    async fn execute_approved(
        &mut self,
        c: &ToolCall,
        call: String,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        // The notification may have outlived our writer. The committed
        // intent still requires reconciliation, even if we cannot hand it off.
        if self.check_writer().is_err() {
            self.ui.notice("无法确认会话写权，请重开会话并核实");
            return Err(Failure::Unresolved);
        }
        let out = match self.product.perform(c, version, cancel).await {
            Ok(out) => out,
            Err(_) => {
                let _ = self.append(Action::Interrupt);
                self.ui.notice("执行结果未知，请重开会话并核实");
                return Err(Failure::Unresolved);
            }
        };
        if self
            .append(Action::Result {
                call,
                content: out.content.clone(),
                failed: out.failed,
            })
            .is_err()
        {
            // An I/O fault poisons the writer. Only a reopen can tell whether
            // the atomic rename happened. Never retry the external effect.
            self.ui.notice("无法确认结果是否已记录，请重开会话并核实");
            return Err(Failure::Unresolved);
        }
        Ok(out)
    }
}
pub use super::runtime::{Recording, Sampling, Start, Turn};
