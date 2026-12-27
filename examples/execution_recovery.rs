//! 离线演示。每个私有会话只投递一份制品，模拟在线回执丢失。
//! 监管者独占原执行记录和恢复入口。不能把它们交给界面或插件。
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Confirmation, Disposition, Entry, Error, Execution, Session, State,
        governance::*,
    },
};
use std::{fs, os::unix::fs::PermissionsExt, sync::mpsc, thread, time::Duration};

struct Closed {
    decision: u64,
    call: String,
    outcome: Disposition,
}

fn deliver(decision: u64, output: mpsc::Sender<&'static str>, call: String) -> Closed {
    let outcome = match output.send("build-73") {
        Ok(()) => Disposition::Succeeded,
        Err(_) => Disposition::Failed,
    };
    drop(output);
    Closed {
        decision,
        call,
        outcome,
    }
}

enum Record {
    Local(Closed),
    Worker(mpsc::Sender<()>, thread::JoinHandle<Option<Closed>>),
}

impl Record {
    fn collect(self) -> Option<Closed> {
        match self {
            Self::Local(record) => Some(record),
            Self::Worker(release, task) => {
                let _ = release.send(());
                task.join().ok()?
            }
        }
    }
}

// 先完成实际投递与清理。等监管者来取证，才交还线程的终态记录。
fn dispatch(
    decision: u64,
    output: mpsc::Sender<&'static str>,
    key: String,
) -> Result<Record, Failure> {
    let (release, wait) = mpsc::channel();
    let (done, cleanup) = mpsc::channel();
    let task = thread::Builder::new()
        .spawn(move || {
            let closed = deliver(decision, output, key);
            done.send(()).ok()?;
            wait.recv().ok()?;
            Some(closed)
        })
        .map_err(|_| Failure::Unresolved)?;
    cleanup.recv().map_err(|_| Failure::Unresolved)?;
    Ok(Record::Worker(release, task))
}

struct Publisher {
    approval: mpsc::Receiver<u64>,
    output: Option<mpsc::Sender<&'static str>>,
    threaded: bool,
    record: Option<Record>,
}

#[async_trait::async_trait]
impl Product for Publisher {
    fn instructions(&self) -> String {
        "投递 build-73".into()
    }
    fn revision(&self) -> String {
        "publisher-v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "publish".into(),
            description: self.instructions(),
            parameters: serde_json::json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Approval {
            summary: self.instructions(),
            version: self.revision(),
        }
    }
    async fn perform(
        &mut self,
        call: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        let key = call_key(self, call).ok_or(Failure::Policy)?;
        if version != self.revision()
            || call.arguments != serde_json::json!({})
            || cancel.is_cancelled()
        {
            return Err(Failure::Policy);
        }
        let decision = self.approval.try_recv().map_err(|_| Failure::Policy)?;
        let output = self.output.take().ok_or(Failure::Policy)?;
        self.record = Some(if self.threaded {
            dispatch(decision, output, key)?
        } else {
            Record::Local(deliver(decision, output, key))
        });
        Err(Failure::Unresolved) // 模拟回执丢失，保留独立记录。
    }
}

// 受信桥只传本次批准序号，不交出凭据。
struct Owner(mpsc::Sender<u64>);

#[async_trait::async_trait]
impl Interaction for Owner {
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, proposal: &Entry) -> Option<bool> {
        Some(
            matches!(&proposal.action, Action::Propose { summary, .. } if summary == "投递 build-73"),
        )
    }
    fn committed(&mut self, entry: &Entry) {
        if matches!(entry.action, Action::Decide { approve: true, .. }) {
            let _ = self.0.send(entry.sequence);
        }
    }
}

type Demo<T> = Result<T, Box<dyn std::error::Error>>;

async fn interrupt(writer: &mut Session, publisher: &mut Publisher, owner: &mut Owner) -> Demo<()> {
    let call = ToolCall {
        id: "send-73".into(),
        name: "publish".into(),
        arguments: serde_json::json!({}),
    };
    writer.apply(
        "ask",
        Action::Begin {
            prompt: publisher.instructions(),
        },
    )?;
    writer.apply(
        "reply",
        Action::Assistant {
            text: String::new(),
            calls: vec![call_key(publisher, &call).ok_or(Error::Invalid)?],
        },
    )?;
    let result = Run {
        session: writer,
        product: publisher,
        ui: owner,
        approval_timeout: Duration::from_secs(30),
    }
    .handle(&call, &Cancellation::new())
    .await;
    if !matches!(result, Err(Failure::Unresolved)) {
        return Err("未复现回执丢失".into());
    }
    Ok(())
}

// 仅适用于这个从空会话开始的单任务。已有 Result 或其他状态时都不签。
fn interrupted(session: &Session, original: &Execution) -> bool {
    let Ok([offer, decision, stop]) = session.since(2) else {
        return false;
    };
    matches!(session.state(), State::Unresolved(key) if key == original.call())
        && matches!(&offer.action, Action::Propose { call, .. } if call == original.call())
        && matches!(decision.action, Action::Decide { proposal, approve: true, .. } if proposal == offer.sequence)
        && decision.sequence == original.decision()
        && stop.action == Action::Interrupt
}

struct Handoff {
    session: Session,
    pending: Option<Execution>,
    record: Option<Record>,
    inbox: mpsc::Receiver<&'static str>,
    _dir: tempfile::TempDir,
}

impl Handoff {
    // 仅匹配完整清理回执才消耗原件。缺证据时监管者继续保管 self。
    fn confirm(&mut self, closed: Option<&Closed>) -> Option<Confirmation> {
        let original = self.pending.as_ref()?;
        let closed = closed?;
        if closed.call != original.call()
            || closed.decision != original.decision()
            || !interrupted(&self.session, original)
        {
            return None;
        }
        Some(self.pending.take()?.confirm(closed.outcome))
    }
}

async fn launch(threaded: bool) -> Demo<Handoff> {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "release".into(),
        product: "publisher".into(),
        workspace: "private".into(),
        model: "offline".into(),
    };
    let mut writer = Session::open(dir.path(), binding.clone())?;
    let mut recovery = writer.execution_recovery()?;
    let (output, inbox) = mpsc::channel();
    let (approved, approval) = mpsc::channel();
    let mut publisher = Publisher {
        approval,
        output: Some(output),
        threaded,
        record: None,
    };
    let mut owner = Owner(approved);
    interrupt(&mut writer, &mut publisher, &mut owner).await?;
    drop(writer);

    // 原监管者仍有私有目录权限，按原绑定重新取得写权。
    Ok(Handoff {
        session: Session::open(dir.path(), binding)?,
        pending: recovery.take()?,
        record: publisher.record,
        inbox,
        _dir: dir,
    })
}

async fn publish(threaded: bool) -> Demo<()> {
    let mut handoff = launch(threaded).await?;
    assert!(handoff.confirm(None).is_none());
    let closed = handoff.record.take().and_then(Record::collect);
    let proof = handoff
        .confirm(closed.as_ref())
        .ok_or("无法核实，保留未决")?;
    let receipt = handoff.session.reconcile("settle-73", &proof)?;
    assert!(receipt.fresh && !receipt.permits_execution());
    assert_eq!(handoff.session.state(), &State::Idle);
    assert_eq!(handoff.inbox.into_iter().collect::<Vec<_>>(), ["build-73"]);
    let source = if threaded {
        "线程退出值"
    } else {
        "本地回执"
    };
    println!("{source}核实投递一次，结清序号 {}。", receipt.sequence);
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Demo<()> {
    publish(false).await?;
    publish(true).await
}

#[tokio::test]
async fn delivery_without_cleanup_proof_or_for_another_job_stays_pending() -> Demo<()> {
    let mut handoff = launch(true).await?;
    // 收件箱已收到制品，线程仍未交回清理证明。
    assert_eq!(handoff.inbox.try_recv()?, "build-73");
    assert!(handoff.confirm(None).is_none());
    let actual = handoff
        .record
        .take()
        .and_then(Record::collect)
        .ok_or("缺少回执")?;
    let wrong = Closed {
        decision: actual.decision + 1,
        call: actual.call.clone(),
        outcome: actual.outcome,
    };
    assert!(handoff.confirm(Some(&wrong)).is_none());
    let unrelated = Closed {
        decision: actual.decision,
        call: "other".into(),
        outcome: actual.outcome,
    };
    assert!(handoff.confirm(Some(&unrelated)).is_none());
    assert_eq!(
        handoff.session.state(),
        &State::Unresolved(actual.call.clone())
    );
    let proof = handoff.confirm(Some(&actual)).ok_or("原凭据丢失")?;
    assert!(handoff.session.reconcile("settle-73", &proof)?.fresh);
    assert_eq!(handoff.session.state(), &State::Idle);
    Ok(())
}

#[tokio::test]
async fn lost_worker_report_cannot_be_replaced_with_a_delivery_observation() -> Demo<()> {
    let mut handoff = launch(true).await?;
    assert_eq!(handoff.inbox.try_recv()?, "build-73");
    let Some(Record::Worker(release, task)) = handoff.record.take() else {
        return Err("缺少工作线程".into());
    };
    drop(release); // 清理后丢失终态回执，仍等待原线程退出。
    let lost = task.join().map_err(|_| "线程异常")?;
    assert!(lost.is_none());
    assert!(handoff.confirm(lost.as_ref()).is_none());
    assert!(handoff.pending.is_some());
    assert!(matches!(handoff.session.state(), State::Unresolved(_)));
    Ok(())
}
