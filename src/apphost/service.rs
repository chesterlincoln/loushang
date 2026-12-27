use super::*;
use crate::{
    agent::{Exit, Failure},
    ai::Cancellation,
    harness::{
        Action, Disposition, Entry, Session, State,
        governance::{Interaction, Product, Run, Start, Turn},
        work::Work,
    },
};
use std::{collections::HashMap, time::Duration};
use tokio::{sync::oneshot, task::JoinHandle};

struct Worker {
    session: Session,
    product: Box<dyn Product>,
    turn: Turn,
}
pub(super) struct Inner {
    pub phase: Phase,
    pub lines: Vec<Line>,
    pub writer: Uuid,
    pub draft: String,
    pub status: String,
    pub preview: Option<String>,
    pub closing: bool,
    note: bool,
    prompts: HashMap<String, String>,
    answers: HashMap<u64, bool>,
    worker: Option<Worker>,
    cancel: Cancellation,
    decision: Option<oneshot::Sender<bool>>,
    job: Option<JoinHandle<()>>,
}
impl Inner {
    pub(super) fn note_recorded(&self) -> bool {
        self.phase == Phase::Unresolved && self.note
    }
    fn record(&mut self, e: &Entry) {
        self.note = matches!(e.action, Action::Note { .. });
        let (kind, text) = match &e.action {
            Action::Begin { prompt } => {
                if let Some(op) = e.op.strip_prefix("user/") {
                    self.prompts.insert(op.into(), prompt.clone());
                }
                ("user", prompt.clone())
            }
            Action::Assistant { text, calls } => {
                self.draft.clear();
                (
                    "assistant",
                    if text.is_empty() && !calls.is_empty() {
                        format!("请求使用 {} 项工具", calls.len())
                    } else {
                        text.clone()
                    },
                )
            }
            Action::Observe {
                content, failed, ..
            } => (if *failed { "denied" } else { "read" }, content.clone()),
            Action::Propose { summary, .. } => ("proposal", summary.clone()),
            Action::Decide {
                proposal, approve, ..
            } => {
                self.answers.insert(*proposal, *approve);
                (
                    "decision",
                    if *approve { "已批准" } else { "已拒绝" }.into(),
                )
            }
            Action::Result {
                content, failed, ..
            } => (if *failed { "failed" } else { "result" }, content.clone()),
            Action::Finish { success, reason } => {
                (if *success { "finish" } else { "stop" }, reason.clone())
            }
            Action::Interrupt => ("stop", "上次运行中断".into()),
            Action::Rename { name, .. } => ("title", name.clone()),
            Action::Resolve { note } | Action::Note { note } => ("note", note.clone()),
            Action::Settled {
                decision, outcome, ..
            } => {
                let status = match outcome {
                    Disposition::Succeeded => "执行成功",
                    Disposition::Failed => "执行失败",
                    Disposition::NotStarted => "未启动",
                    Disposition::Cancelled => "已取消",
                };
                (
                    "settled",
                    format!("执行方确认审批 #{decision} 的任务{status}"),
                )
            }
        };
        self.lines.push(Line {
            sequence: e.sequence,
            kind: kind.into(),
            text,
        });
    }
    pub fn work(&self) -> Work {
        self.worker
            .as_ref()
            .map(|w| w.product.work(&w.session))
            .unwrap_or_default()
    }
    pub fn stop(&mut self) {
        if matches!(self.phase, Phase::Pending(_) | Phase::Running) {
            self.cancel.cancel();
            self.decision = None;
            self.preview = None;
            self.status = "正在停止".into();
            self.phase = Phase::Stopping;
        }
    }
}
impl App {
    /// Check before acquiring a session. This neither grants authority nor
    /// establishes whether an earlier request was accepted. [App::open]
    /// validates the final turn again.
    pub fn check_pairing(turn: &Turn) -> Result<(), Error> {
        if turn.options.pairing != crate::ai::Pairing::Strict {
            return Err(Error::StrictPairingRequired);
        }
        Ok(())
    }

    /// The caller binds a trusted product and its workspace before issuing clients.
    /// Check the model and session state before requiring strict tool pairing.
    /// An error releases the supplied session without undoing prior recovery.
    pub fn open(
        session: Session,
        product: impl Product + 'static,
        turn: Turn,
    ) -> Result<Self, Error> {
        if session.binding().model != turn.model.id().to_string() {
            return Err(Error::Conflict);
        }
        let (phase, status) = match session.state() {
            State::Idle => (Phase::Idle, "就绪"),
            State::Unresolved(_) => (Phase::Unresolved, "结果不明，等待原执行方确认"),
            _ => return Err(Error::Busy),
        };
        Self::check_pairing(&turn)?;
        let mut s = Inner {
            phase,
            lines: vec![],
            writer: Uuid::new_v4(),
            draft: String::new(),
            status: status.into(),
            preview: None,
            closing: false,
            note: false,
            prompts: HashMap::new(),
            answers: HashMap::new(),
            worker: None,
            cancel: Cancellation::new(),
            decision: None,
            job: None,
        };
        for entry in session.since(0).map_err(|_| Error::Unavailable)? {
            s.record(entry)
        }
        if s.note_recorded() {
            s.status = "已记录备注，仍待执行方确认".into();
        }
        s.worker = Some(Worker {
            session,
            product: Box::new(product),
            turn,
        });
        Ok(Self {
            inner: Arc::new(Mutex::new(s)),
        })
    }
    /// Await all tool cleanup before releasing the exclusive session lock.
    pub async fn shutdown(self) -> Result<(), Error> {
        let job = {
            let mut s = lock(&self.inner)?;
            s.closing = true;
            s.stop();
            s.job.take()
        };
        let result = if let Some(j) = job {
            j.await.map_err(|_| Error::Unavailable)
        } else {
            Ok(())
        };
        let mut s = lock(&self.inner)?;
        s.phase = Phase::Closed;
        s.worker = None;
        result
    }
}
impl Drop for App {
    fn drop(&mut self) {
        if let Ok(mut s) = self.inner.lock() {
            s.closing = true;
            s.stop();
            s.worker = None;
        }
    }
}

struct Bridge(Arc<Mutex<Inner>>);
#[async_trait::async_trait]
impl Interaction for Bridge {
    fn text(&mut self, delta: &str) {
        if let Ok(mut s) = self.0.lock()
            && s.draft.len() + delta.len() <= 262144
        {
            s.draft.push_str(delta);
        }
    }
    fn notice(&mut self, notice: &str) {
        if let Ok(mut s) = self.0.lock() {
            s.status = notice.into()
        }
    }
    fn committed(&mut self, e: &Entry) {
        if let Ok(mut s) = self.0.lock() {
            s.record(e)
        }
    }
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        let Action::Propose { summary, .. } = &e.action else {
            return None;
        };
        let (tx, rx) = oneshot::channel();
        {
            let mut s = self.0.lock().ok()?;
            if s.phase != Phase::Running || s.cancel.is_cancelled() {
                return None;
            }
            s.phase = Phase::Pending(e.sequence);
            s.status = "请核对本次操作".into();
            s.preview = Some(summary.clone());
            s.decision = Some(tx);
        }
        rx.await.ok()
    }
}

async fn drive(
    mut worker: Worker,
    op: String,
    input: String,
    mut ui: Bridge,
    cancel: Cancellation,
) {
    let mut turn = worker.turn.clone();
    turn.options.cancellation = cancel;
    let result = Run {
        session: &mut worker.session,
        product: worker.product.as_mut(),
        ui: &mut ui,
        approval_timeout: Duration::from_secs(180),
    }
    .start(&op, &input, turn)
    .await;
    if let Ok(mut s) = ui.0.lock() {
        s.preview = None;
        s.decision = None;
        s.draft.clear();
        let unresolved = matches!(worker.session.state(), State::Unresolved(_));
        let fault = result.is_err()
            || !matches!(worker.session.state(), State::Idle | State::Unresolved(_));
        s.phase = if fault {
            Phase::Fault
        } else if unresolved {
            Phase::Unresolved
        } else {
            Phase::Idle
        };
        s.status = if fault {
            "记录不可用，请重新打开会话核实".into()
        } else if unresolved {
            "结果不明，等待原执行方确认".into()
        } else {
            match result {
                Ok(Start::Finished(r)) => match r.exit {
                    Exit::Complete => "本轮已结束".into(),
                    Exit::Failed(Failure::Cancelled) => "已停止".into(),
                    Exit::Failed(Failure::Policy) => "授权失效，请发起新请求".into(),
                    Exit::Failed(Failure::Model(crate::ai::CallError::Authentication)) => {
                        "请检查模型凭证并重新启动".into()
                    }
                    other => format!("未完成 · {other:?}"),
                },
                _ => "已受理过该请求".into(),
            }
        };
        if !s.closing && !fault {
            s.worker = Some(worker);
        }
    }
}
impl Client {
    pub fn send(&self, op: &str, prompt: &str) -> Result<bool, Error> {
        let mut s = self.owner()?;
        if prompt.trim().is_empty()
            || prompt.len() > 16384
            || op.trim().is_empty()
            || op.len() > 128
        {
            return Err(Error::Invalid);
        }
        if let Some(old) = s.prompts.get(op) {
            return if old == prompt {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if s.phase != Phase::Idle {
            return Err(Error::Busy);
        }
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| Error::Unavailable)?;
        let worker = s.worker.take().ok_or(Error::Unavailable)?;
        s.prompts.insert(op.into(), prompt.into());
        s.cancel = Cancellation::new();
        s.phase = Phase::Running;
        s.status = "处理中".into();
        s.job = Some(runtime.spawn(drive(
            worker,
            op.into(),
            prompt.into(),
            Bridge(self.inner.clone()),
            s.cancel.clone(),
        )));
        Ok(true)
    }
    pub fn approve(&self, proposal: u64, allow: bool) -> Result<bool, Error> {
        let mut s = self.owner()?;
        if let Some(old) = s.answers.get(&proposal) {
            return if *old == allow {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if s.phase != Phase::Pending(proposal) {
            return Err(Error::Stale);
        }
        let sender = s.decision.take().ok_or(Error::Stale)?;
        sender.send(allow).map_err(|_| Error::Stale)?;
        s.answers.insert(proposal, allow);
        s.status = "正在确认".into();
        s.preview = None;
        s.phase = Phase::Running;
        Ok(true)
    }
    /// Record one observation only. The original executor must still confirm the outcome.
    pub fn resolve(&self, note: &str) -> Result<(), Error> {
        let mut s = self.owner()?;
        if s.phase != Phase::Unresolved || s.note_recorded() {
            return Err(Error::Stale);
        }
        if note.trim().is_empty() || note.len() > 512 {
            return Err(Error::Invalid);
        }
        let worker = s.worker.as_mut().ok_or(Error::Unavailable)?;
        let receipt = match worker.session.apply(
            &Uuid::new_v4().to_string(),
            Action::Note { note: note.into() },
        ) {
            Ok(r) => r,
            Err(_) => {
                s.phase = Phase::Fault;
                s.status = "备注提交未确认，请重新打开会话核对".into();
                return Err(Error::Unavailable);
            }
        };
        let e = worker
            .session
            .since(receipt.sequence - 1)
            .ok()
            .and_then(|v| v.first())
            .cloned()
            .ok_or(Error::Unavailable)?;
        s.record(&e);
        s.status = "已记录备注，仍待执行方确认".into();
        Ok(())
    }
}
