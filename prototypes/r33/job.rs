use super::{
    ActionAt, Actor, Site, Ticket,
    ports::{Access, CopyRecord, ProductPort, Reviewer},
};
use loushang::{
    agent::Failure,
    ai::{Cancellation, ToolCall},
    harness::{
        Action, Binding, Confirmation, Disposition, ExecutionRecovery, Session, State,
        governance::{Run, call_key},
    },
    hosting::StateLease,
};
use std::{
    fs::File,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

pub struct Executor {
    writer: Option<Session>,
    recovery: ExecutionRecovery,
    proof: Option<Confirmation>,
    site: Site,
    path: PathBuf,
    lease: StateLease,
    held: Option<StateLease>,
    saved: Vec<CopyRecord>,
    next: u64,
    key: String,
}

fn writer(path: &Path, lease: &StateLease) -> Result<Session, Failure> {
    let file = File::open(path).map_err(|_| Failure::Storage)?;
    lease.confirm(&file).map_err(|_| Failure::Storage)?;
    Session::open(
        path,
        Binding {
            session: "local".into(),
            workspace: "private".into(),
            product: "archive".into(),
            model: "offline".into(),
        },
    )
    .map_err(|_| Failure::Storage)
}

impl Executor {
    pub(super) fn open(site: Site, path: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let lease = site.roots.state_dir()?;
        if std::fs::read_dir(path)?.next().is_some() {
            return Err("原会话须先核实，不可覆盖".into());
        }
        let mut session = writer(path, &lease).map_err(|_| "无法绑定原会话")?;
        if !session.since(0)?.is_empty() {
            return Err("已有历史，需单独恢复".into());
        }
        let recovery = session.execution_recovery()?;
        Ok(Self {
            site,
            path: path.to_owned(),
            lease,
            writer: Some(session),
            recovery,
            proof: None,
            held: None,
            saved: vec![],
            next: 1,
            key: String::new(),
        })
    }

    pub fn archived(&self) -> usize {
        self.saved.len()
    }
    pub fn latest_target(&self) -> Option<&str> {
        self.saved.last().map(|record| record.target.as_str())
    }
    pub fn needs_cleanup(&self) -> bool {
        self.held.is_some()
    }

    fn begin(&mut self, seq: u64, actor: Actor, ticket: &Ticket) -> Result<(), Failure> {
        let mut book = self.site.checked()?;
        book.access(actor, ticket)?;
        if book.busy {
            return Err(Failure::Unresolved);
        }
        if seq != self.next {
            return Err(Failure::Duplicate);
        }
        self.next = seq.checked_add(1).ok_or(Failure::Policy)?;
        book.busy = true;
        Ok(())
    }

    pub async fn archive<F>(
        &mut self,
        seq: u64,
        actor: Actor,
        ticket: &Ticket,
        approve: bool,
        mut at: F,
    ) -> Result<bool, Failure>
    where
        F: FnMut(super::Point) + Send,
    {
        self.begin(seq, actor, ticket)?;
        let access = Access {
            site: &self.site,
            actor,
            ticket,
            hook: Mutex::new(&mut at as &mut ActionAt),
        };
        let mut ui = Reviewer {
            access: &access,
            approve,
            approved: false,
        };
        let mut product = ProductPort {
            access: &access,
            archive: &mut self.saved,
            held: &mut self.held,
        };
        let call = ToolCall {
            id: seq.to_string(),
            name: "archive".into(),
            arguments: serde_json::json!({}),
        };
        self.key = call_key(&product, &call).ok_or(Failure::Policy)?;
        let session = self.writer.as_mut().ok_or(Failure::Storage)?;
        enqueue(session, seq, &self.key)?;
        let result = Run {
            session,
            ui: &mut ui,
            product: &mut product,
            approval_timeout: Duration::from_secs(180),
        }
        .handle(&call, &Cancellation::new())
        .await?;
        session
            .apply(
                &format!("end-{seq}"),
                Action::Finish {
                    success: !result.failed,
                    reason: "已核对".into(),
                },
            )
            .map_err(|_| Failure::Storage)?;
        self.site.lock()?.busy = false;
        Ok(!result.failed)
    }

    /// 只能由原执行者根据本机记录结清，调用者不提供结论。
    pub fn maintain(&mut self) -> Result<Option<Disposition>, Failure> {
        if !self.site.lock()?.busy {
            return Ok(None);
        }
        self.held.take();
        self.site.roots.verify().map_err(|_| Failure::Policy)?;
        self.reopen()
    }

    fn reopen(&mut self) -> Result<Option<Disposition>, Failure> {
        if let Some(session) = &mut self.writer {
            session.recover().map_err(|_| Failure::Storage)?;
        }
        self.writer.take();
        let mut session = writer(&self.path, &self.lease)?;
        let outcome = self.settle(&mut session)?;
        self.recovery = session.execution_recovery().map_err(|_| Failure::Storage)?;
        self.writer = Some(session);
        self.site.lock()?.busy = false;
        Ok(outcome)
    }

    fn verify_call(&self, session: &Session) -> Result<(), Failure> {
        let call = session
            .since(0)
            .map_err(|_| Failure::Storage)?
            .iter()
            .rev()
            .find_map(|entry| match &entry.action {
                Action::Assistant { calls, .. } => calls.first(),
                _ => None,
            });
        if call != Some(&self.key) {
            return Err(Failure::Unresolved);
        }
        Ok(())
    }

    fn prepare_proof(&mut self, session: &Session, outcome: Disposition) -> Result<(), Failure> {
        if self.proof.is_none() {
            let original = self
                .recovery
                .take()
                .map_err(|_| Failure::Unresolved)?
                .ok_or(Failure::Unresolved)?;
            if original.call() != self.key
                || session.state() != &State::Unresolved(self.key.clone())
            {
                return Err(Failure::Unresolved);
            }
            self.proof = Some(original.confirm(outcome));
        }
        Ok(())
    }

    fn settle(&mut self, session: &mut Session) -> Result<Option<Disposition>, Failure> {
        self.verify_call(session)?;
        if session.state() == &State::Idle && self.proof.is_none() {
            return Ok(None);
        }
        let outcome = if self
            .saved
            .last()
            .is_some_and(|record| record.key == self.key)
        {
            Disposition::Succeeded
        } else {
            Disposition::NotStarted
        };
        self.prepare_proof(session, outcome)?;
        let proof = self.proof.as_ref().ok_or(Failure::Unresolved)?;
        session
            .reconcile(&format!("settle-{}", self.next - 1), proof)
            .map_err(|_| Failure::Storage)?;
        self.proof = None;
        Ok(Some(outcome))
    }
}
fn enqueue(session: &mut Session, seq: u64, key: &str) -> Result<(), Failure> {
    session
        .apply(
            &format!("begin-{seq}"),
            Action::Begin {
                prompt: "归档一份".into(),
            },
        )
        .map_err(|_| Failure::Storage)?;
    session
        .apply(
            &format!("call-{seq}"),
            Action::Assistant {
                text: String::new(),
                calls: vec![key.into()],
            },
        )
        .map_err(|_| Failure::Storage)?;
    Ok(())
}
