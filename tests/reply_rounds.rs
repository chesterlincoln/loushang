//! 离线模拟可信记录器。准备记录只保留在内存中，重开的是会话。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part},
    harness::{
        Action, Binding, Entry, Error, ReplyAnchor, Session, SessionSnapshot, governance::*,
    },
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, SyncSender},
    },
    time::Duration,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Attempt {
    call: String,
    number: u16,
    anchor: Vec<u8>,
}

struct Journal {
    sites: Vec<(u16, u64)>,
    records: SyncSender<Attempt>,
}

impl Recording for Journal {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        assert_eq!(site.reply_anchor.head(), site.head);
        self.sites.push((site.round, site.head));
        Ok(Arc::new(Bound(site.reply_anchor, self.records.clone())))
    }
}

struct Bound(ReplyAnchor, SyncSender<Attempt>);

#[async_trait::async_trait]
impl ai::Recorder for Bound {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        _: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        self.1
            .try_send(Attempt {
                call: p.call_id.into(),
                number: p.attempt,
                anchor: serde_json::to_vec(&self.0).map_err(|_| CallError::Recording)?,
            })
            .map_err(|_| CallError::Recording)
    }
}

struct Desk;

#[async_trait::async_trait]
impl Product for Desk {
    fn revision(&self) -> String {
        "desk-v1".into()
    }
    fn instructions(&self) -> String {
        "查询今日余票".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "tickets".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, call: &ai::ToolCall) -> Request {
        assert_eq!(call.name, "tickets");
        Request::Observed(Outcome {
            content: "余票 2 张".into(),
            failed: false,
        })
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

#[async_trait::async_trait]
impl Interaction for Desk {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

const PROMPT: &str = "还有票吗？";
const SAME_TEXT: &str = "余票查询";

async fn request_tickets(out: &ai::Output) -> Result<(), CallError> {
    out.emit(Part::Text(SAME_TEXT.into())).await?;
    out.emit(Part::ToolStart {
        index: 0,
        id: "availability".into(),
        name: "tickets".into(),
    })
    .await?;
    out.emit(Part::Arguments {
        index: 0,
        fragment: "{}".into(),
    })
    .await?;
    out.emit(Part::End(ai::Stop::ToolUse)).await
}

struct Offline(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        match input.context.messages.last() {
            Some(Message::User(prompt)) if prompt == PROMPT => Ok(json!(prompt)),
            Some(Message::Tool {
                content,
                failed: false,
                ..
            }) => Ok(json!(content)),
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        match self.0.fetch_add(1, Ordering::SeqCst) {
            0 => {
                assert_eq!(body, PROMPT);
                request_tickets(out).await
            }
            1 => {
                assert_eq!(body, "余票 2 张");
                Err(CallError::Unavailable)
            }
            2 => {
                assert_eq!(body, "余票 2 张");
                out.emit(Part::Text(SAME_TEXT.into())).await?;
                out.emit(Part::End(ai::Stop::Complete)).await
            }
            _ => Err(CallError::InvalidInput),
        }
    }
}

async fn query(session: &mut Session, turn: Turn, journal: &mut Journal) -> TestResult<Start> {
    Run {
        session,
        product: &mut Desk,
        ui: &mut Desk,
        approval_timeout: Duration::from_secs(5),
    }
    .start_recorded("today", PROMPT, turn, journal)
    .await
    .map_err(|cause| format!("受理今日余票查询失败 {cause:?}").into())
}

fn private_dir() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
}

fn restore(attempt: &Attempt) -> TestResult<ReplyAnchor> {
    assert!(!attempt.call.is_empty());
    assert!(attempt.anchor.len() <= 1024);
    Ok(serde_json::from_slice(&attempt.anchor)?)
}

fn check_replies(view: &SessionSnapshot, first: &ReplyAnchor, second: &ReplyAnchor) -> TestResult {
    let log = view.since(0)?;
    assert_eq!(log.len(), 5);
    assert_eq!(first.locate(view)?, Some(&log[1]));
    assert_eq!(second.locate(view)?, Some(&log[3]));
    let Action::Assistant { text, calls } = &log[1].action else {
        return Err("首轮缺少工具请求".into());
    };
    assert_eq!(text, SAME_TEXT);
    assert_eq!(calls.len(), 1);
    assert_eq!(
        log[2].action,
        Action::Observe {
            call: calls[0].clone(),
            content: "余票 2 张".into(),
            failed: false,
        }
    );
    assert_eq!(
        log[3].action,
        Action::Assistant {
            text: SAME_TEXT.into(),
            calls: vec![]
        }
    );
    assert_ne!(log[1].op, log[3].op);
    Ok(())
}

fn inspect(dir: &tempfile::TempDir, binding: &Binding) -> TestResult<SessionSnapshot> {
    Session::inspect(dir.path(), binding)?.ok_or_else(|| "会话不可见".into())
}

fn reject_substitute(view: &SessionSnapshot, second: &ReplyAnchor) -> TestResult {
    let dir = private_dir()?;
    let mut other = Session::open(dir.path(), view.binding().clone())?;
    let log = view.since(0)?;
    for entry in &log[..3] {
        other.apply(&entry.op, entry.action.clone())?;
    }
    let before = inspect(&dir, view.binding())?;
    assert_eq!(second.locate(&before), Ok(None));
    // 在同一位置写下完全相同的回复，只改变操作号。
    other.apply(
        "b048d285-91e3-4f65-a76a-34d91f0553ab",
        log[3].action.clone(),
    )?;
    let after = inspect(&dir, view.binding())?;
    assert_eq!(second.locate(&after), Err(Error::Stale));
    Ok(())
}

fn round_anchors(attempts: &mpsc::Receiver<Attempt>) -> TestResult<(ReplyAnchor, ReplyAnchor)> {
    let a = attempts.try_recv()?;
    let b = attempts.try_recv()?;
    let retry = attempts.try_recv()?;
    assert_eq!((a.number, b.number, retry.number), (1, 1, 2));
    assert_ne!(a.call, b.call);
    assert_eq!(b.call, retry.call);
    let first = restore(&a)?;
    let second = restore(&b)?;
    assert!(first != second);
    assert!(second == restore(&retry)?);
    assert_eq!((first.head(), second.head()), (1, 3));

    Ok((first, second))
}

fn offline_fixture(sends: Arc<AtomicUsize>) -> TestResult<(tempfile::TempDir, Binding, Turn)> {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let binding = Binding {
        session: "trip".into(),
        product: "desk".into(),
        workspace: "travel".into(),
        model: model.id().to_string(),
    };
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Offline(sends));
    turn.options.max_attempts = 2;
    Ok((private_dir()?, binding, turn))
}

async fn run_once(
    dir: &tempfile::TempDir,
    binding: &Binding,
    turn: Turn,
    journal: &mut Journal,
) -> TestResult {
    let mut session = Session::open(dir.path(), binding.clone())?;
    let Start::Finished(report) = query(&mut session, turn, journal).await? else {
        return Err("首次受理被判为重放".into());
    };
    assert_eq!(report.exit, Exit::Complete);
    assert_eq!((report.turns, report.tools), (2, 1));
    assert_eq!(journal.sites, [(1, 1), (2, 3)]);
    Ok(())
}

async fn check_replay(
    reopened: &mut Session,
    turn: Turn,
    journal: &mut Journal,
    view: &SessionSnapshot,
) -> TestResult {
    assert!(matches!(
        query(reopened, turn, journal).await?,
        Start::Replayed(1)
    ));
    assert_eq!(journal.sites.len(), 2);
    assert_eq!(reopened.since(0)?, view.since(0)?);
    Ok(())
}

#[tokio::test]
async fn retry_shares_one_anchor_and_reopened_replies_require_their_own_operation() -> TestResult {
    let sends = Arc::new(AtomicUsize::new(0));
    let (dir, binding, turn) = offline_fixture(sends.clone())?;
    let (records, attempts) = mpsc::sync_channel(3);
    let mut journal = Journal {
        sites: Vec::new(),
        records,
    };
    run_once(&dir, &binding, turn.clone(), &mut journal).await?;
    assert_eq!(sends.load(Ordering::SeqCst), 3);

    let (first, second) = round_anchors(&attempts)?;
    let mut reopened = Session::open(dir.path(), binding.clone())?;
    let view = inspect(&dir, &binding)?;
    check_replies(&view, &first, &second)?;
    reject_substitute(&view, &second)?;
    check_replay(&mut reopened, turn, &mut journal, &view).await?;
    assert!(matches!(
        attempts.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    assert_eq!(sends.load(Ordering::SeqCst), 3);
    Ok(())
}
