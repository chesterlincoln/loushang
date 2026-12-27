//! A trusted host owns the session and the execution port for the duration of a turn.
use super::{Action, Entry, Session, State};
use crate::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Entropy failure must stop the operation, including attempts to close a
// failed turn. Never substitute another ID or panic while settling a write.
pub(super) fn new_operation() -> Result<String, Failure> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| Failure::Storage)?;
    Ok(uuid::Builder::from_random_bytes(bytes)
        .into_uuid()
        .to_string())
}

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
    /// Managed bridges must check the original binding and latch a denial
    /// (Failure::Policy). Stay bounded and local, including during streaming.
    /// Recheck inside each callback before delivery. A callback does not
    /// acknowledge visibility. The default is for unguarded hosts only.
    fn verify(&self) -> Result<(), Failure> {
        Ok(())
    }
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

pub(super) fn valid_timeout(ttl: Duration) -> bool {
    (1..=3600).contains(&ttl.as_secs()) && ttl.subsec_nanos() == 0
}

struct Window {
    deadline: tokio::time::Instant,
    end: Duration,
}

impl Window {
    fn new(ttl: Duration) -> Result<Self, Failure> {
        if !valid_timeout(ttl) {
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

    fn time(&self, run: &mut Run<'_>) -> Result<u64, Failure> {
        let time = now()?;
        if time >= self.end || tokio::time::Instant::now() >= self.deadline {
            run.notify("审批已过期，未执行，请重新申请");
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
    fn notify(&mut self, reason: &str) {
        if self.check_writer().is_ok() {
            self.ui.notice(reason);
        }
    }

    pub(super) fn append(&mut self, action: Action) -> Result<u64, Failure> {
        self.append_at(&new_operation()?, action)
    }

    pub(super) fn append_at(&mut self, op: &str, action: Action) -> Result<u64, Failure> {
        self.ui.verify()?;
        self.commit(op, action)
    }

    // A revoked task may still settle earlier effects. It cannot start
    // a proposal or publish a new observation from a slow inspection.
    fn inspected(&mut self, action: Action, cancel: &Cancellation) -> Result<u64, Failure> {
        self.ui.verify()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        self.commit(&new_operation()?, action)
    }

    fn commit(&mut self, op: &str, action: Action) -> Result<u64, Failure> {
        let sequence = self.store_at(op, action)?;
        self.publish(sequence)?;
        Ok(sequence)
    }

    fn store(&mut self, action: Action) -> Result<u64, Failure> {
        self.store_at(&new_operation()?, action)
    }

    // Called immediately after binding verification. The session alone
    // decides whether a write is fresh and grants execution.
    fn store_at(&mut self, op: &str, action: Action) -> Result<u64, Failure> {
        let approval = matches!(action, Action::Decide { approve: true, .. });
        let receipt = self
            .session
            .apply(op, action)
            .map_err(|_| Failure::Storage)?;
        if !receipt.fresh || approval && !receipt.permits_execution() {
            return Err(Failure::Storage);
        }
        Ok(receipt.sequence)
    }

    pub(super) fn publish(&mut self, sequence: u64) -> Result<(), Failure> {
        self.ui.verify()?;
        let entry = self
            .session
            .since(sequence - 1)
            .ok()
            .and_then(|s| s.first())
            .ok_or(Failure::Storage)?;
        self.ui.committed(entry);
        self.ui.verify()
    }

    /// Drive one already committed call in the host, including a possible refusal.
    /// A positive decision can be durable even on failure. Reopen the original
    /// storage and investigate Unresolved. Never replay an effect from this log.
    /// A Policy failure after Result leaves that result intact. Never infer
    /// completion or replay permission from a notification or its absence.
    /// Writer checks read the log synchronously. Run on a dedicated worker.
    pub async fn handle(
        &mut self,
        c: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.ui.verify()?;
        let key = call_key(self.product, c);
        let entries = self.session.since(0).map_err(|_| Failure::Storage)?;
        let expected = expected_call(entries);
        if self.session.state() != &State::Running {
            return Err(Failure::Policy);
        }
        let result = match (expected, key) {
            (Some(id), Some(key)) if *id == key => self.decide(c, key, cancel).await,
            (Some(id), _) if id.starts_with(&format!("{:x}.", Sha256::digest(&c.id))) => {
                self.notify("调用或能力已变，请重新申请");
                Err(Failure::Policy)
            }
            _ => return Err(Failure::Policy),
        };
        if matches!(result, Err(Failure::Cancelled | Failure::Policy)) {
            self.finish_interrupted(cancel)?;
        }
        result
    }

    fn finish_interrupted(&mut self, cancel: &Cancellation) -> Result<(), Failure> {
        if !matches!(self.session.state(), State::Running | State::Pending(_)) {
            return Ok(());
        }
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
        self.session.verify_owner().map_err(|_| Failure::Storage)?;
        // Approval delivery can revoke the root even while this session
        // remains writable. Both authorities must still permit the handoff.
        self.ui.verify()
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
                self.inspected(
                    Action::Observe {
                        call,
                        content: o.content.clone(),
                        failed: o.failed,
                    },
                    cancel,
                )?;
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
        let proposal = self.inspected(
            Action::Propose {
                call: call.into(),
                summary: summary.into(),
                version: version.into(),
                expires: window.expires(),
            },
            cancel,
        )?;
        let approve = self.ask(proposal, &window, cancel).await?;
        if approve && !self.current_plan(c, call, summary, version, cancel)? {
            self.notify("审批内容已变，未执行，请重新申请");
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
        // Recheck before the clock and token: verification may itself take time.
        self.ui.verify()?;
        let time = window.time(self)?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        let sequence = self.store(Action::Decide {
            proposal,
            approve,
            version: version.into(),
            now: time,
        })?;
        if approve {
            self.session
                .retain_execution()
                .map_err(|_| Failure::Unresolved)?;
        }
        self.publish(sequence)
            .map_err(|err| if approve { Failure::Unresolved } else { err })
    }

    async fn ask(
        &mut self,
        proposal: u64,
        window: &Window,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        self.check_writer()?;
        window.time(self)?;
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
        self.check_writer()?;
        let Some(approve) = decision else {
            self.notify("审批已超时或断开，未执行，请重新申请");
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
        self.check_writer().map_err(|_| Failure::Unresolved)?;
        if cancel.is_cancelled() {
            return Err(Failure::Unresolved);
        }
        let out = match self.product.perform(c, version, cancel).await {
            Ok(out) => out,
            Err(_) => {
                if self.append(Action::Interrupt).is_ok() {
                    self.notify("执行结果未知，请重开会话并核实");
                }
                return Err(Failure::Unresolved);
            }
        };
        self.record_result(call, &out)?;
        Ok(out)
    }

    fn record_result(&mut self, call: String, out: &Outcome) -> Result<(), Failure> {
        self.ui.verify().map_err(|_| Failure::Unresolved)?;
        let sequence = self
            .store(Action::Result {
                call,
                content: out.content.clone(),
                failed: out.failed,
            })
            .map_err(|_| Failure::Unresolved)?;
        // A confirmed result cannot become unresolved on cleanup or notification failure.
        self.session
            .release_execution()
            .map_err(|_| Failure::Storage)?;
        self.publish(sequence)
    }
}
pub use super::runtime::{Recording, Sampling, Start, Turn};
