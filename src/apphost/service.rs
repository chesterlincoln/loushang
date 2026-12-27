mod attempt;
mod transcript;

use super::{interaction::Notice, *};
use crate::{
    agent::{Exit, Failure},
    ai::Cancellation,
    harness::{
        Action, Entry, Session, State,
        governance::{Interaction, Product, Run, Start, Turn},
        work::Work,
    },
};
use std::{cell::Cell, collections::HashMap, time::Duration};
use tokio::{sync::oneshot, task::JoinHandle};

// Only the service and a running worker own the grant. Clients may outlive both.
pub(super) type Grant = Mutex<dyn Fn() -> bool + Send>;

struct Worker {
    _grant: Option<Arc<Grant>>,
    session: Session,
    product: Box<dyn Product>,
    turn: Turn,
}
// A retired binding must never become an unrestricted legacy session.
// Observers may outlive shutdown, but must not keep the root handles alive.
enum Scope {
    Unbound,
    Guarded {
        active: std::sync::Weak<Grant>,
        denied: Cell<bool>,
    },
}

impl Scope {
    fn check_transport(&self, turn: &Turn) -> Result<(), Error> {
        if matches!(self, Scope::Guarded { .. })
            && (turn.options.adapter.is_none() || turn.options.trace.is_some())
        {
            return Err(Error::Denied);
        }
        Ok(())
    }

    fn verify(&self) -> Result<(), Error> {
        match self {
            Self::Unbound => Ok(()),
            Self::Guarded { active, denied } => {
                let grant = active.upgrade().ok_or(Error::Closed)?;
                if denied.get() || !grant.lock().map_err(|_| Error::Unavailable)?() {
                    denied.set(true);
                    return Err(Error::Denied);
                }
                Ok(())
            }
        }
    }
}

pub(super) struct Inner {
    binding: Scope,
    pub phase: Phase,
    pub lines: Vec<Line>,
    pub writer: Uuid,
    pub draft: String,
    pub(super) status: Notice,
    pub preview: Option<String>,
    pub closing: bool,
    note: bool,
    prompts: HashMap<String, String>,
    answers: HashMap<u64, bool>,
    worker: Option<Worker>,
    cancel: Arc<Cancellation>,
    decision: Option<oneshot::Sender<bool>>,
    job: Option<JoinHandle<()>>,
}
impl Inner {
    fn initial(session: &Session, turn: &Turn) -> Result<(Phase, Notice), Error> {
        if session.binding().model != turn.model.id().to_string() {
            return Err(Error::Conflict);
        }
        match session.state() {
            State::Idle => Ok((Phase::Idle, Notice::Ready)),
            State::Unresolved(_) => Ok((Phase::Unresolved, "结果不明，等待原执行方确认".into())),
            _ => Err(Error::Busy),
        }
    }

    fn can_submit(&self, op: &str, prompt: &str) -> Result<bool, Error> {
        if prompt.trim().is_empty()
            || prompt.len() > 16384
            || op.trim().is_empty()
            || op.len() > 128
        {
            return Err(Error::Invalid);
        }
        if let Some(old) = self.prompts.get(op) {
            return if old == prompt {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.phase != Phase::Idle {
            return Err(Error::Busy);
        }
        Ok(true)
    }

    fn restore(
        binding: Scope,
        session: &Session,
        (phase, status): (Phase, Notice),
    ) -> Result<Self, Error> {
        let mut s = Inner {
            binding,
            phase,
            lines: vec![],
            writer: Uuid::new_v4(),
            draft: String::new(),
            status,
            preview: None,
            closing: false,
            note: false,
            prompts: HashMap::new(),
            answers: HashMap::new(),
            worker: None,
            cancel: Arc::new(Cancellation::new()),
            decision: None,
            job: None,
        };
        for entry in session.since(0).map_err(|_| Error::Unavailable)? {
            s.record(entry)
        }
        if s.note_recorded() {
            s.status = "已记录备注，仍待执行方确认".into();
        }
        Ok(s)
    }

    pub(super) fn cursor_after(&self, after: u64) -> Result<u64, Error> {
        let cursor = self.lines.last().map_or(0, |l| l.sequence);
        (after <= cursor).then_some(cursor).ok_or(Error::Invalid)
    }

    pub(super) fn verify(&self) -> Result<(), Error> {
        self.binding.verify()
    }

    pub(super) fn verify_view(&self) -> Result<(), Error> {
        if self.closing && !matches!(self.binding, Scope::Unbound) {
            return Err(Error::Closed);
        }
        self.verify()
    }

    pub(super) fn note_recorded(&self) -> bool {
        self.phase == Phase::Unresolved && self.note
    }

    fn check_note(&self, note: &str) -> Result<(), Error> {
        if self.phase != Phase::Unresolved || self.note_recorded() {
            return Err(Error::Stale);
        }
        if note.trim().is_empty() || note.len() > 512 {
            return Err(Error::Invalid);
        }
        Ok(())
    }

    fn record(&mut self, entry: &Entry) {
        self.note = matches!(entry.action, Action::Note { .. });
        match &entry.action {
            Action::Begin { prompt } => {
                if let Some(op) = entry.op.strip_prefix("user/") {
                    self.prompts.insert(op.into(), prompt.clone());
                }
            }
            Action::Assistant { .. } => self.draft.clear(),
            Action::Decide {
                proposal, approve, ..
            } => {
                self.answers.insert(*proposal, *approve);
            }
            _ => {}
        }
        self.lines.push(transcript::line(entry));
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
            self.draft.clear();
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
        Self::open_with(session, product, turn, None)
    }

    /// Bind one trusted, non-renewable grant to this service instance.
    /// The check runs synchronously under the service lock. It must be bounded,
    /// must not re-enter the service and must remain false after revocation.
    /// Only a freshly verified instance may use a replacement grant.
    /// The host must select the adapter explicitly and leave direct tracing off.
    /// An implicit transport or direct trace would bypass the per-attempt check.
    /// A recorder must also be trusted for bounded nonblocking local cleanup
    /// after denial, takeover or shutdown. The original receiver can still
    /// get the terminal outcome and transport observations. It must not
    /// re-enter this service, start new work or deliver results to a client.
    pub fn open_guarded(
        session: Session,
        product: impl Product + 'static,
        turn: Turn,
        active: impl Fn() -> bool + Send + 'static,
    ) -> Result<Self, Error> {
        Self::open_with(session, product, turn, Some(Arc::new(Mutex::new(active))))
    }

    fn open_with(
        session: Session,
        product: impl Product + 'static,
        turn: Turn,
        grant: Option<Arc<Grant>>,
    ) -> Result<Self, Error> {
        let binding = grant
            .as_ref()
            .map_or(Scope::Unbound, |grant| Scope::Guarded {
                active: Arc::downgrade(grant),
                denied: Cell::new(false),
            });
        binding.verify()?;
        let initial = Inner::initial(&session, &turn)?;
        binding.check_transport(&turn)?;
        Self::check_pairing(&turn)?;
        let mut s = Inner::restore(binding, &session, initial)?;
        s.verify()?;
        s.worker = Some(Worker {
            _grant: grant.clone(),
            session,
            product: Box::new(product),
            turn,
        });
        Ok(Self {
            inner: Arc::new(Mutex::new(s)),
            _grant: grant,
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
        result
    }
}
impl Drop for App {
    fn drop(&mut self) {
        // Cleanup is still necessary after a poisoned lock. Never re-open access.
        // The transport or product destructor can itself observe the closed host.
        let worker = {
            let mut s = self
                .inner
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            s.closing = true;
            s.stop();
            s.worker.take()
        };
        drop(worker);
    }
}

#[derive(Clone)]
struct Task {
    writer: Uuid,
    cancel: Arc<Cancellation>,
}

impl Task {
    fn current(&self, state: &Inner) -> bool {
        Arc::ptr_eq(&self.cancel, &state.cancel)
    }

    // Takeover and closing stop the original task before releasing the lock.
    // Only that task may settle its existing effects under the original grant.
    fn verify(&self, state: &Inner) -> Result<(), Failure> {
        if !self.current(state)
            || ((state.closing || state.writer != self.writer) && !self.cancel.is_cancelled())
        {
            return Err(Failure::Policy);
        }
        state.verify().map_err(|_| Failure::Policy)
    }

    fn running(&self, state: &Inner) -> bool {
        state.phase == Phase::Running && !self.cancel.is_cancelled() && self.verify(state).is_ok()
    }
}

struct Bridge {
    service: Arc<Mutex<Inner>>,
    task: Task,
}

#[async_trait::async_trait]
impl Interaction for Bridge {
    fn verify(&self) -> Result<(), Failure> {
        let state = self.service.lock().map_err(|_| Failure::Policy)?;
        self.task.verify(&state)
    }
    fn text(&mut self, delta: &str) {
        if let Ok(mut s) = self.service.lock()
            && self.task.running(&s)
            && s.draft.len() + delta.len() <= 262144
        {
            s.draft.push_str(delta);
        }
    }
    fn notice(&mut self, notice: &str) {
        if let Ok(mut s) = self.service.lock()
            && self.task.running(&s)
        {
            s.status = notice.into()
        }
    }
    fn committed(&mut self, e: &Entry) {
        if let Ok(mut s) = self.service.lock()
            && self.task.verify(&s).is_ok()
        {
            s.record(e)
        }
    }
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        let Action::Propose { summary, .. } = &e.action else {
            return None;
        };
        let (tx, rx) = oneshot::channel();
        {
            let mut s = self.service.lock().ok()?;
            if !self.task.running(&s) {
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

async fn drive(mut worker: Worker, op: String, input: String, mut ui: Bridge, turn: Turn) {
    let result = Run {
        session: &mut worker.session,
        product: worker.product.as_mut(),
        ui: &mut ui,
        approval_timeout: Duration::from_secs(180),
    }
    .start(&op, &input, turn)
    .await;
    if let Ok(mut s) = ui.service.lock()
        && ui.task.current(&s)
    {
        s.preview = None;
        s.decision = None;
        s.draft.clear();
        (s.phase, s.status) = completion(worker.session.state(), result);
        if !s.closing && s.phase != Phase::Fault {
            s.worker = Some(worker);
        }
    }
}

fn completion(state: &State, result: Result<Start, Failure>) -> (Phase, Notice) {
    match (state, result) {
        (State::Unresolved(_), Ok(_)) => (Phase::Unresolved, "结果不明，等待原执行方确认".into()),
        (State::Idle, Ok(Start::Finished(report))) => (Phase::Idle, exit_notice(report.exit)),
        (State::Idle, Ok(Start::Replayed(_))) => (Phase::Idle, "已受理过该请求".into()),
        _ => (Phase::Fault, "记录不可用，请重新打开会话核实".into()),
    }
}

fn exit_notice(exit: Exit) -> Notice {
    match exit {
        Exit::Complete => Notice::Finished,
        Exit::Failed(Failure::Cancelled) => "已停止".into(),
        Exit::Failed(Failure::Policy) => "授权失效，请发起新请求".into(),
        Exit::Failed(Failure::Model(crate::ai::CallError::Authentication)) => {
            "请检查模型凭证并重新启动".into()
        }
        other => Notice::Message(format!("未完成 · {other:?}")),
    }
}
impl Client {
    /// Check the current writer and its grant without exposing session data.
    /// Internal cancellation remains available even if the binding is lost.
    pub fn verify_control(&self) -> Result<(), Error> {
        let s = self.owner()?;
        if !matches!(s.binding, Scope::Guarded { .. }) {
            return Err(Error::Denied);
        }
        s.verify()
    }

    pub fn send(&self, op: &str, prompt: &str) -> Result<bool, Error> {
        let mut s = self.owner()?;
        s.verify()?;
        if !s.can_submit(op, prompt)? {
            return Ok(false);
        }
        let runtime = tokio::runtime::Handle::try_current().map_err(|_| Error::Unavailable)?;
        let task = Task {
            writer: s.writer,
            cancel: Arc::new(Cancellation::new()),
        };
        let turn = s.task_turn(&self.inner, &task)?;
        let worker = s.worker.take().ok_or(Error::Unavailable)?;
        s.prompts.insert(op.into(), prompt.into());
        s.cancel = task.cancel.clone();
        s.phase = Phase::Running;
        s.status = "处理中".into();
        s.job = Some(runtime.spawn(drive(
            worker,
            op.into(),
            prompt.into(),
            Bridge {
                service: self.inner.clone(),
                task,
            },
            turn,
        )));
        Ok(true)
    }
    pub fn approve(&self, proposal: u64, allow: bool) -> Result<bool, Error> {
        let mut s = self.owner()?;
        s.verify()?;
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
        s.verify()?;
        s.check_note(note)?;
        let worker = s.worker.as_mut().ok_or(Error::Unavailable)?;
        let e = worker.append_note(note).inspect_err(|_| {
            s.phase = Phase::Fault;
            s.status = "备注提交未确认，请重新打开会话核对".into();
        })?;
        s.verify()?;
        s.record(&e);
        s.status = "已记录备注，仍待执行方确认".into();
        Ok(())
    }
}

impl Worker {
    fn append_note(&mut self, note: &str) -> Result<Entry, Error> {
        let receipt = self
            .session
            .apply(
                &Uuid::new_v4().to_string(),
                Action::Note { note: note.into() },
            )
            .map_err(|_| Error::Unavailable)?;
        self.session
            .since(receipt.sequence - 1)
            .ok()
            .and_then(|v| v.first())
            .cloned()
            .ok_or(Error::Unavailable)
    }
}
