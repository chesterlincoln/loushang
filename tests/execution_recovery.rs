//! 在真实记录落盘后的通知边界撤权。执行方独占唯一的投递许可。
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Disposition, Entry, Error, ExecutionRecovery, Session, State,
        governance::*,
    },
};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, sync::mpsc, time::Duration};

struct Permit {
    call: String,
    output: mpsc::Sender<String>,
}

#[derive(Default)]
struct Courier {
    permit: Option<Permit>,
    handoffs: usize,
}

#[async_trait::async_trait]
impl Product for Courier {
    fn instructions(&self) -> String {
        "投递本次制品".into()
    }
    fn revision(&self) -> String {
        "courier-v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "ship".into(),
            description: self.instructions(),
            parameters: serde_json::json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, call: &ToolCall) -> Request {
        Request::Approval {
            summary: self.instructions(),
            version: call_key(self, call).unwrap(),
        }
    }
    async fn perform(
        &mut self,
        call: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        self.handoffs += 1;
        let permit = self.permit.take().unwrap();
        assert_eq!(permit.call, version);
        assert_eq!(call_key(self, call).as_deref(), Some(version));
        assert!(!cancel.is_cancelled());
        permit.output.send(permit.call).unwrap();
        Ok(Outcome {
            content: "已投递".into(),
            failed: false,
        })
    }
}

enum Loss {
    WriterAfterApproval,
    AudienceAfterResult,
    None,
}

struct Bridge<'a> {
    path: &'a Path,
    loss: Loss,
    revoked: bool,
}

fn mode(path: &Path, bits: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(bits)).unwrap();
}

#[async_trait::async_trait]
impl Interaction for Bridge<'_> {
    fn verify(&self) -> Result<(), Failure> {
        if self.revoked {
            Err(Failure::Policy)
        } else {
            Ok(())
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, entry: &Entry) -> Option<bool> {
        assert!(matches!(entry.action, Action::Propose { .. }));
        Some(true)
    }
    fn committed(&mut self, entry: &Entry) {
        match (&self.loss, &entry.action) {
            (Loss::WriterAfterApproval, Action::Decide { approve: true, .. }) => {
                mode(self.path, 0o500)
            }
            (Loss::AudienceAfterResult, Action::Result { .. }) => self.revoked = true,
            _ => {}
        }
    }
}

fn directory() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

struct Job {
    dir: tempfile::TempDir,
    writer: Session,
    courier: Courier,
    inbox: mpsc::Receiver<String>,
    call: ToolCall,
    key: String,
}

impl Job {
    fn new() -> Self {
        let dir = directory();
        let writer = Session::open(
            dir.path(),
            Binding {
                session: "shipment".into(),
                product: "courier".into(),
                workspace: "private".into(),
                model: "offline".into(),
            },
        )
        .unwrap();
        let call = ToolCall {
            id: "dispatch".into(),
            name: "ship".into(),
            arguments: serde_json::json!({}),
        };
        let (output, inbox) = mpsc::channel();
        let mut courier = Courier::default();
        let key = call_key(&courier, &call).unwrap();
        courier.permit = Some(Permit {
            call: key.clone(),
            output,
        });
        Self {
            dir,
            writer,
            courier,
            inbox,
            call,
            key,
        }
    }

    async fn drive(&mut self, loss: Loss) -> Failure {
        self.writer
            .apply(
                "job",
                Action::Begin {
                    prompt: "投递".into(),
                },
            )
            .unwrap();
        self.writer
            .apply(
                "plan",
                Action::Assistant {
                    text: String::new(),
                    calls: vec![self.key.clone()],
                },
            )
            .unwrap();
        Run {
            session: &mut self.writer,
            product: &mut self.courier,
            ui: &mut Bridge {
                path: self.dir.path(),
                loss,
                revoked: false,
            },
            approval_timeout: Duration::from_secs(30),
        }
        .handle(&self.call, &Cancellation::new())
        .await
        .unwrap_err()
    }

    fn reopen(self) -> (tempfile::TempDir, Session) {
        let binding = self.writer.binding().clone();
        drop(self.writer);
        let reopened = Session::open(self.dir.path(), binding).unwrap();
        (self.dir, reopened)
    }

    fn revoke_unused_permit(&mut self) {
        assert_eq!(self.courier.handoffs, 0);
        let permit = self.courier.permit.take().unwrap();
        assert_eq!(permit.call, self.key);
        drop(permit);
        assert_eq!(self.inbox.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    }
}

#[tokio::test]
async fn approved_but_undelivered_requires_the_unused_permit_and_original_decision() {
    let mut job = Job::new();
    let mut recovery: ExecutionRecovery = job.writer.execution_recovery().unwrap();
    assert_eq!(
        job.drive(Loss::WriterAfterApproval).await,
        Failure::Unresolved
    );
    assert_eq!(job.writer.recover(), Err(Error::Io));
    assert!(matches!(recovery.take(), Err(Error::Busy)));
    // 唯一许可仍归原执行方，独立核销。不能凭未看到通知判断未启动。
    job.revoke_unused_permit();
    let key = job.key.clone();
    mode(job.dir.path(), 0o700);
    let (dir, mut current) = job.reopen();
    let original = std::thread::spawn(move || {
        let item = recovery.take().unwrap().unwrap();
        assert!(recovery.take().unwrap().is_none());
        item
    })
    .join()
    .unwrap();
    assert_eq!(original.call(), key);
    assert_eq!(current.state(), &State::Unresolved(key.clone()));
    assert!(matches!(current.take_execution(), Err(Error::State)));
    assert!(matches!(current.execution_recovery(), Err(Error::State)));
    let [offer, yes, stop] = current.since(2).unwrap() else {
        panic!("expected a single interrupted approval")
    };
    assert!(matches!(&offer.action, Action::Propose { call, .. } if call == &key));
    assert!(
        matches!(yes.action, Action::Decide { proposal, approve: true, .. } if proposal == offer.sequence)
    );
    assert_eq!(yes.sequence, original.decision());
    assert_eq!(stop.action, Action::Interrupt);
    let yes = yes.clone();
    let replay = current.apply(&yes.op, yes.action).unwrap();
    assert!(!replay.fresh && !replay.permits_execution());
    current
        .apply(
            "note",
            Action::Note {
                note: "等待原执行者".into(),
            },
        )
        .unwrap();
    assert_eq!(
        current.apply(
            "new",
            Action::Begin {
                prompt: "重试".into()
            }
        ),
        Err(Error::State)
    );
    let proof = original.confirm(Disposition::NotStarted);
    let other_dir = directory();
    let mut other = Session::open(other_dir.path(), current.binding().clone()).unwrap();
    assert_eq!(other.reconcile("report", &proof), Err(Error::Stale));
    assert!(other.since(0).unwrap().is_empty());

    // 拒绝一次写入。只重开并复用原确认与操作号。
    mode(dir.path(), 0o500);
    assert_eq!(current.reconcile("report", &proof), Err(Error::Io));
    let binding = current.binding().clone();
    drop(current);
    mode(dir.path(), 0o700);
    let mut restored = Session::open(dir.path(), binding).unwrap();
    assert_eq!(restored.state(), &State::Unresolved(key.clone()));
    let receipt = restored.reconcile("report", &proof).unwrap();
    assert!(receipt.fresh && !receipt.permits_execution());
    let retry = restored.reconcile("report", &proof).unwrap();
    assert!(!retry.fresh && !retry.permits_execution());
    assert_eq!(retry.sequence, receipt.sequence);
    assert_eq!(restored.reconcile("another", &proof), Err(Error::State));
    assert_eq!(restored.state(), &State::Idle);
    let [end] = restored.since(6).unwrap() else {
        panic!("expected a single report")
    };
    assert_eq!(
        end.action,
        Action::Settled {
            decision: yes.sequence,
            call: key,
            outcome: Disposition::NotStarted
        }
    );
}

#[tokio::test]
async fn losing_the_audience_after_result_never_yields_a_second_report() {
    let mut job = Job::new();
    let mut recovery = job.writer.execution_recovery().unwrap();
    assert_eq!(job.drive(Loss::AudienceAfterResult).await, Failure::Policy);
    assert_eq!(job.courier.handoffs, 1);
    assert_eq!(job.inbox.try_recv().unwrap(), job.key);
    assert_eq!(job.inbox.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert!(matches!(recovery.take(), Err(Error::Busy)));
    let key = job.key.clone();
    let (_dir, mut current) = job.reopen();
    assert!(recovery.take().unwrap().is_none());
    assert!(matches!(current.take_execution(), Err(Error::State)));
    assert_eq!(current.state(), &State::Idle);
    let [saved, stop] = current.since(4).unwrap() else {
        panic!("expected durable result and interrupted turn")
    };
    assert_eq!(
        saved.action,
        Action::Result {
            call: key,
            content: "已投递".into(),
            failed: false
        }
    );
    assert_eq!(stop.action, Action::Interrupt);
}

#[tokio::test]
async fn abandoned_registration_cannot_be_reissued_or_silently_bypassed() {
    let mut job = Job::new();
    let recovery = job.writer.execution_recovery().unwrap();
    assert!(matches!(job.writer.execution_recovery(), Err(Error::State)));
    drop(recovery);
    assert!(matches!(job.writer.execution_recovery(), Err(Error::State)));
    assert_eq!(job.drive(Loss::None).await, Failure::Unresolved);
    job.revoke_unused_permit();
    assert!(matches!(job.writer.take_execution(), Err(Error::State)));
    let key = job.key.clone();
    let (_dir, mut current) = job.reopen();
    assert_eq!(current.state(), &State::Unresolved(key));
    assert!(matches!(current.take_execution(), Err(Error::State)));
    assert!(matches!(current.execution_recovery(), Err(Error::State)));
}
