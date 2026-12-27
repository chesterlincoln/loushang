// 每次只授权一份本地任务。内存中的意图跨越本次运行，不能抵抗进程退出。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Part},
    harness::{
        Action, Binding, Entry, ReplyAnchor, Session, SessionSnapshot, State,
        governance::{
            Interaction, Outcome, Product, Recording, Request, Run, Sampling, Start, Turn,
        },
    },
};
use serde_json::{Value, json};
use std::{
    fs::{self, Permissions},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::Path,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::sync::Notify;

type Test<T = ()> = Result<T, Box<dyn std::error::Error>>;
const PROMPT: &str = "提取日程中的时间：九点开会";
const ANSWER: &str = "九点";

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    DropDuringRecord,
    CancelBeforeSend,
    CancelAtSend,
    CancelAfterReply,
    ReplaceAtPreview,
    RevokeAtPublication,
}

struct Probe {
    fault: Fault,
    stop: ai::Cancellation,
    intent: OnceLock<(String, u16, Vec<u8>)>,
    paused: Notify,
    sends: AtomicUsize,
    complete: OnceLock<(String, u16)>,
}

#[async_trait::async_trait]
impl ai::Adapter for Probe {
    fn prepare(&self, request: ai::Request<'_>) -> Result<Value, CallError> {
        match request.context.messages.as_slice() {
            [ai::Message::User(text)] if text == PROMPT => Ok(json!({"schedule":text})),
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, Ordering::Relaxed);
        assert!(self.intent.get().is_some());
        if self.fault == Fault::CancelAtSend {
            self.stop.cancel();
            return Err(CallError::Cancelled);
        }
        out.emit(Part::Text(ANSWER.into())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

struct Permit<'a>(&'a Binding, &'a ai::Model, Arc<Probe>);
struct Attempt(ReplyAnchor, Arc<Probe>);

impl Recording for Permit<'_> {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        assert_eq!(site.binding, self.0);
        assert!(site.model == self.1);
        assert_eq!(site.product_revision, "schedule-v1");
        assert_eq!((site.begin, site.head, site.round), (1, 1, 1));
        assert_eq!(site.reply_anchor.head(), site.head);
        Ok(Arc::new(Attempt(site.reply_anchor, self.2.clone())))
    }
}

#[async_trait::async_trait]
impl ai::Recorder for Attempt {
    // record_attempt 的默认实现将逐次准备记录转交到这里。
    async fn record(&self, p: ai::Prepared<'_>) -> Result<(), CallError> {
        let bytes = serde_json::to_vec(&self.0).map_err(|_| CallError::Recording)?;
        self.1
            .intent
            .set((p.call_id.into(), p.attempt, bytes))
            .map_err(|_| CallError::Recording)?;
        match self.1.fault {
            Fault::DropDuringRecord => {
                self.1.paused.notify_one();
                std::future::pending().await
            }
            Fault::CancelBeforeSend => self.1.stop.cancel(),
            _ => {}
        }
        Ok(())
    }

    fn finished(&self, outcome: ai::Outcome<'_>) {
        if outcome.result != Ok(ai::Stop::Complete) {
            return;
        }
        self.1
            .complete
            .get_or_init(|| (outcome.call_id.into(), outcome.attempts));
        if self.1.fault == Fault::CancelAfterReply {
            self.1.stop.cancel();
        }
    }
}

struct Schedule;
#[async_trait::async_trait]
impl Product for Schedule {
    fn revision(&self) -> String {
        "schedule-v1".into()
    }
    fn instructions(&self) -> String {
        "只返回时间".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        unreachable!()
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::DirBuilder::new().mode(0o700).create(path)
}

// 可在完整预览时替换目录。若收到已提交的回复，保留条目并撤销发布权限。
#[derive(Default)]
struct Bridge<'a> {
    replace_at_preview: Option<&'a Path>,
    preview: String,
    published: Option<Entry>,
}
#[async_trait::async_trait]
impl Interaction for Bridge<'_> {
    fn committed(&mut self, entry: &Entry) {
        if self.replace_at_preview.is_some() {
            assert!(matches!(entry.action, Action::Begin { .. }));
        }
        if matches!(entry.action, Action::Assistant { .. }) {
            assert!(self.published.is_none());
            assert_eq!(self.preview, ANSWER);
            self.published = Some(entry.clone());
        }
    }
    fn verify(&self) -> Result<(), Failure> {
        if self.published.is_some() {
            Err(Failure::Policy)
        } else {
            Ok(())
        }
    }
    fn text(&mut self, text: &str) {
        assert!(self.published.is_none());
        self.preview.push_str(text);
        if let Some(path) = self
            .replace_at_preview
            .filter(|_| !text.is_empty() && self.preview == ANSWER)
        {
            // 只替换测试目录内的子目录，原日志与占位目录都保留到核对结束。
            let swapped =
                fs::rename(path, path.with_file_name("original")).and_then(|_| private_dir(path));
            assert!(swapped.is_ok(), "{swapped:?}");
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
}

async fn exercise(
    session: &mut Session,
    model: ai::Model,
    probe: &Arc<Probe>,
    path: &Path,
) -> Option<Entry> {
    let binding = session.binding().clone();
    let mut permit = Permit(&binding, &model, probe.clone());
    let mut turn = Turn::new(model.clone());
    turn.options.adapter = Some(probe.clone());
    turn.options.cancellation = probe.stop.clone();
    let mut bridge = Bridge {
        replace_at_preview: (probe.fault == Fault::ReplaceAtPreview).then_some(path),
        ..Default::default()
    };
    let mut run = Run {
        session,
        product: &mut Schedule,
        ui: &mut bridge,
        approval_timeout: Duration::from_secs(5),
    };
    tokio::select! {
        _ = probe.paused.notified() => assert!(probe.fault == Fault::DropDuringRecord),
        result = run.start_recorded("time", PROMPT, turn, &mut permit) => match probe.fault {
            Fault::DropDuringRecord => panic!("准备回调未暂停"),
            Fault::ReplaceAtPreview => assert!(matches!(result, Err(Failure::Storage))),
            Fault::RevokeAtPublication => assert!(matches!(result, Err(Failure::Policy))),
            _ => assert!(matches!(result, Ok(Start::Finished(report)) if report.exit == Exit::Failed(Failure::Cancelled))),
        }
    }
    if matches!(
        probe.fault,
        Fault::CancelAfterReply | Fault::ReplaceAtPreview
    ) {
        // 预览可以早于提交，但不能当作历史记录。
        assert_eq!(bridge.preview, ANSWER);
        assert!(bridge.published.is_none());
    }
    bridge.published
}

fn recover_anchor(probe: &Probe) -> Test<ReplyAnchor> {
    let (call, attempt, bytes) = probe.intent.get().ok_or("缺少准备意图")?;
    assert!(!call.is_empty());
    assert_eq!(*attempt, 1);
    assert!(bytes.len() <= 1024);
    if matches!(
        probe.fault,
        Fault::CancelAfterReply | Fault::ReplaceAtPreview | Fault::RevokeAtPublication
    ) {
        assert_eq!(probe.complete.get(), Some(&(call.clone(), 1)));
    } else {
        assert!(probe.complete.get().is_none());
    }
    Ok(serde_json::from_slice(bytes)?)
}

fn check_stored(fault: Fault, before: &SessionSnapshot, published: Option<&Entry>) -> Test {
    match fault {
        Fault::DropDuringRecord | Fault::ReplaceAtPreview => assert!(before.since(1)?.is_empty()),
        Fault::RevokeAtPublication => {
            let entry = published.ok_or("未进入发布")?;
            assert_eq!(
                entry.action,
                Action::Assistant {
                    text: ANSWER.into(),
                    calls: vec![]
                }
            );
            assert_eq!(before.since(1)?, std::slice::from_ref(entry));
        }
        _ => assert!(matches!(
            before.since(1)?,
            [Entry {
                action: Action::Finish { success: false, .. },
                ..
            }]
        )),
    }
    Ok(())
}

fn check_recovery(fault: Fault, before: &SessionSnapshot, after: &SessionSnapshot) -> Test {
    if matches!(
        fault,
        Fault::DropDuringRecord | Fault::ReplaceAtPreview | Fault::RevokeAtPublication
    ) {
        assert_eq!(before.state(), &State::Running);
        assert!(matches!(
            after.since(before.revision())?,
            [Entry {
                action: Action::Interrupt,
                ..
            }]
        ));
    } else {
        assert_eq!(before.state(), &State::Idle);
        assert_eq!(after.since(0)?, before.since(0)?);
    }
    Ok(())
}

fn run_once(
    path: &Path,
    binding: &Binding,
    model: ai::Model,
    probe: &Arc<Probe>,
) -> Test<Option<Entry>> {
    let mut session = Session::open(path, binding.clone())?;
    // 独立运行时随本次调用退出，丢弃运行的情形也先收回异步任务再释放会话。
    let published = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()?
        .block_on(async {
            tokio::time::timeout(
                Duration::from_secs(5),
                exercise(&mut session, model, probe, path),
            )
            .await
        })?;
    if probe.fault == Fault::ReplaceAtPreview {
        assert!(session.since(1)?.is_empty());
    }
    drop(session);
    Ok(published)
}

fn check_history(
    path: &Path,
    binding: &Binding,
    probe: &Probe,
    published: Option<&Entry>,
    sends: usize,
) -> Test {
    assert_eq!(probe.sends.load(Ordering::Relaxed), sends);
    let anchor = recover_anchor(probe)?;
    let inspect =
        || -> Test<_> { Session::inspect(path, binding)?.ok_or_else(|| "找不到会话".into()) };
    let before = inspect()?;
    assert_eq!(anchor.locate(&before)?, published);
    check_stored(probe.fault, &before, published)?;
    let reopened = Session::open(path, binding.clone())?;
    let after = inspect()?;
    assert_eq!(reopened.state(), &State::Idle);
    assert_eq!(after.since(0)?, reopened.since(0)?);
    assert_eq!(anchor.locate(&after)?, published);
    check_recovery(probe.fault, &before, &after)?;
    assert_eq!(probe.sends.load(Ordering::Relaxed), sends);
    Ok(())
}

fn schedule() -> Test<(ai::Model, Binding)> {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let binding = Binding {
        session: "time".into(),
        product: "schedule".into(),
        workspace: "desk".into(),
        model: model.id().to_string(),
    };
    Ok((model, binding))
}

fn check(fault: Fault, sends: usize) -> Test {
    let (model, binding) = schedule()?;
    let dir = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let probe = Arc::new(Probe {
        fault,
        stop: ai::Cancellation::new(),
        intent: OnceLock::new(),
        paused: Notify::new(),
        sends: AtomicUsize::new(0),
        complete: OnceLock::new(),
    });
    let path = dir.path().join("live");
    private_dir(&path)?;
    let published = run_once(&path, &binding, model, &probe)?;
    let original = if fault == Fault::ReplaceAtPreview {
        assert!(fs::read_dir(&path)?.next().is_none());
        dir.path().join("original")
    } else {
        path
    };
    check_history(&original, &binding, &probe, published.as_ref(), sends)
}

#[test]
fn no_local_reply_on_either_side_of_send() -> Test {
    check(Fault::CancelBeforeSend, 0)?;
    check(Fault::CancelAtSend, 1)
}

#[test]
fn intent_without_confirmation_survives_dropping_the_run() -> Test {
    check(Fault::DropDuringRecord, 0)
}

#[test]
fn complete_model_notification_does_not_prove_commit() -> Test {
    check(Fault::CancelAfterReply, 1)
}

#[test]
fn publication_failure_does_not_erase_the_committed_reply() -> Test {
    check(Fault::RevokeAtPublication, 1)
}

#[test]
fn losing_the_writer_after_preview_prevents_commit_publication_and_resend() -> Test {
    check(Fault::ReplaceAtPreview, 1)
}
