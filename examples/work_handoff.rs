//! Linux 离线演示。一次标题任务在重试时失去确认，接手人只核对记录。
//! 受信宿主独占一个新工作、一条分支和原会话，授权与装配代次全程固定。
//! 固定标识仅限这个隔离实例。册帧和独立校验值只存内存，临时目录退出即清理。
//! 实际宿主须另行持久保管原件、关联与最新位置，核权并隔离未决工作。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message},
    harness::{
        Action, Binding, Entry, Session,
        governance::{Interaction, Outcome, Product, Request, Run, Sampling, Start, Turn},
        model_input::{
            Projection,
            archive::Checkpoint,
            gate::{
                Assembly, Authority, Evidence, Fault, Gate, Lease, Mount, Purpose, Refusal,
                Retired, Site, Source, Worker,
            },
            journal::{self, Journal},
        },
    },
    harnesswork::{Admission, Ledger, Origin, Scope, Step, WorkId, rebuild},
    production::handoff::{Book, Sample, Status},
};
use serde_json::{Value, json};
use std::{
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::Duration,
};

type Demo<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
const SOURCE: [u8; 32] = [13; 32];
const SITE: [u8; 32] = [21; 32];
const CHANGE: &str = "修复表格滚动时标题遮挡内容的问题。";
const REVISION: &str = "headline-v1";

fn accept(binding: &Binding, origin: &Origin) -> Demo<rebuild::Frame> {
    let scope = Scope {
        product: binding.product.clone(),
        workspace: binding.workspace.clone(),
    };
    let mut ledger = Ledger::new(scope.clone())?;
    let head = ledger.accept(Admission {
        operation: "accept-1".into(),
        work: WorkId {
            scope,
            id: "work-1".into(),
        },
        target: "release-note".into(),
        revision: 1,
        batch: "batch-1".into(),
        binding: "snapshot-1".into(),
        method: "draft".into(),
        method_revision: 1,
        steps: vec![Step {
            id: "title".into(),
            role: "editor".into(),
        }],
        origins: vec![origin.clone()],
    })?;
    Ok(ledger.capture(&head)?)
}

const APPROVED: Assembly = Assembly {
    profile: [4; 32],
    mount_profile: [4; 32],
    mount: Mount {
        graph: [2; 32],
        runtime: [3; 32],
        generation: 1,
    },
};

struct Host {
    source: Source,
    origin: Origin,
    binding: Binding,
    model: ai::Model,
    bound: Option<(Sample, Evidence)>,
    book: Book,
    bytes: Vec<u8>,
    seals: SyncSender<[u8; 32]>,
}

impl Host {
    // 以两个内存位置模拟保管。生产环境须在每个回调成功前完成独立持久确认。
    fn save(&mut self) -> Result<(), Refusal> {
        let frame = self.book.freeze().map_err(|_| Refusal::Storage)?;
        self.bytes = frame.bytes;
        self.seals
            .try_send(frame.seal)
            .map_err(|_| Refusal::Storage)
    }

    fn checked(&mut self, site: Site) -> Result<(&Sample, &mut Book), Refusal> {
        let (sample, facts) = self.bound.as_ref().ok_or(Refusal::Policy)?;
        if sample.site != site || *facts != self.current() {
            return Err(Refusal::Policy);
        }
        Ok((sample, &mut self.book))
    }

    fn current(&self) -> Evidence {
        // 模拟单个主任务的装配和已提交注册，实际由宿主分别读取。
        Evidence {
            purpose: Purpose::Main,
            assembly: APPROVED,
            registration: Mount {
                graph: [2; 32],
                runtime: [3; 32],
                generation: 1,
            },
        }
    }
}

impl Authority for Host {
    fn source(&self) -> &Source {
        &self.source
    }

    fn observe(&self, sample: &Sampling<'_>) -> Result<Evidence, Refusal> {
        if sample.binding != &self.binding || sample.model != &self.model {
            return Err(Refusal::Policy);
        }
        Ok(self.current())
    }

    fn bind(&mut self, sample: Sampling<'_>, facts: Evidence) -> Result<Site, Refusal> {
        if self.bound.is_some()
            || sample.product_revision != REVISION
            || (sample.begin, sample.head, sample.round) != (1, 1, 1)
        {
            return Err(Refusal::Policy);
        }
        let site = Site::new(SITE)?;
        let saved = Sample::capture(self.origin.clone(), SOURCE, site, &sample)
            .map_err(|_| Refusal::Policy)?;
        self.bound = Some((saved, facts));
        Ok(site)
    }

    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        if input.prepared() != json!({"change": CHANGE}).to_string().as_bytes() {
            return Err(Refusal::Policy);
        }
        let (sample, book) = self.checked(site)?;
        book.intent(sample, before, input)
            .map_err(|_| Refusal::Storage)?;
        self.save()
    }

    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        let (_, book) = self.checked(site)?;
        if input.attempt() == 2 {
            // 故障注入。准备日志已追加，独立回执仍未写入。
            return Err(Refusal::Storage);
        }
        book.confirm(site, at, input)
            .map_err(|_| Refusal::Storage)?;
        self.save()
    }
}

fn reconcile(book: &Book, history: &journal::Readback) -> Demo {
    let statuses = book.audit(&[(SOURCE, history)])?;
    if statuses != [Status::Confirmed, Status::Visible] || history.observed().count != 2 {
        return Err("两次准备与独立回执不符".into());
    }
    let site = Site::new(SITE).map_err(|_| "采样标识无效")?;
    let attempts: Vec<_> = book.by_site(SOURCE, site).collect();
    let [first, retry] = attempts.as_slice() else {
        return Err("未找到同一采样的两次尝试".into());
    };
    if first.call_id() != retry.call_id() || (first.number(), retry.number()) != (1, 2) {
        return Err("重试与原调用不符".into());
    }
    Ok(())
}

fn assemble(source: Source, seals: SyncSender<[u8; 32]>) -> Demo<(Host, rebuild::Frame)> {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let binding = Binding {
        session: "release".into(),
        product: "headline".into(),
        workspace: "demo".into(),
        model: model.id().to_string(),
    };
    let origin = Origin {
        store: "local-1".into(),
        session: binding.session.clone(),
        branch: "main".into(),
    };
    let original = accept(&binding, &origin)?;
    let accepted = rebuild::Readback::open(&original.mark, &original.bytes)?;
    let host = Host {
        source,
        origin,
        binding,
        model,
        bound: None,
        book: Book::new(&accepted)?,
        bytes: Vec::new(),
        seals,
    };
    Ok((host, original))
}

async fn write_title(
    session: &mut Session,
    gate: &mut Gate<Host>,
    model: ai::Model,
    sends: Arc<AtomicUsize>,
    stop: ai::Cancellation,
) -> Result<Start, Failure> {
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Offline(sends));
    turn.options.max_attempts = 2;
    turn.options.cancellation = stop;
    let mut run = Run {
        session,
        product: &mut Headline,
        ui: &mut Silent,
        approval_timeout: Duration::from_secs(5),
    };
    run.start_recorded("title", CHANGE, turn, gate).await
}

fn private() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
}

fn verify_handoff(
    retired: Retired<Host>,
    original: &rebuild::Frame,
    trusted: Receiver<[u8; 32]>,
    floor: Checkpoint,
    data: &File,
    control: &File,
) -> Demo<Option<Fault>> {
    drop(retired.journal);
    let bytes = retired.authority.bytes;
    drop(retired.authority.book);
    let history = journal::inspect(SOURCE, floor, data, control)?;
    let seals: Vec<_> = trusted.try_iter().collect();
    let [_, _, latest] = seals.as_slice() else {
        return Err("缺少独立保管的校验值".into());
    };
    let accepted = rebuild::Readback::open(&original.mark, &original.bytes)?;
    let book = Book::restore(&accepted, *latest, &bytes)?;
    reconcile(&book, &history)?;
    Ok(retired.failure)
}

fn verify_outcome(
    session: &Session,
    sends: usize,
    result: Result<Start, Failure>,
    fault: Option<Fault>,
) -> Demo {
    let expected = Exit::Failed(Failure::Model(CallError::Recording));
    if fault != Some(Fault::Confirm(Refusal::Storage))
        || !matches!(result, Ok(Start::Finished(r)) if r.exit == expected)
    {
        return Err("请另行核查任务与确认故障".into());
    }
    let replies = session
        .since(0)?
        .iter()
        .filter(|e| matches!(e.action, Action::Assistant { .. }))
        .count();
    if (sends, replies) != (1, 0) {
        return Err("离线发送次数或已提交回复数异常".into());
    }
    println!("标题任务未完成。首次准备已确认，重试准备可见但尚未确认。");
    println!("离线发送回调 1 次，本地回复 0 条。投递需另查，不能据此重发或结案。");
    Ok(())
}

async fn task(worker: Worker, source: Source, lease: Lease, stop: ai::Cancellation) -> Demo {
    // 两次意图、一次确认。核对方保管接收端，校验值不从待验册帧提取。
    let (seals, trusted) = sync_channel(3);
    let (host, original) = assemble(source, seals)?;
    let dirs = [private()?, private()?, private()?];
    run(&dirs, host, &original, trusted, &worker, lease, stop).await
}

async fn run(
    dirs: &[tempfile::TempDir; 3],
    host: Host,
    original: &rebuild::Frame,
    trusted: Receiver<[u8; 32]>,
    worker: &Worker,
    lease: Lease,
    stop: ai::Cancellation,
) -> Demo {
    let [sessions, data, control] = dirs;
    let (data, control) = (File::open(data.path())?, File::open(control.path())?);
    let mut session = Session::open(sessions.path(), host.binding.clone())?;
    let journal = Journal::create(SOURCE, &data, &control)?;
    let floor = journal.confirmed();
    let model = host.model.clone();
    let mut gate = Gate::new(worker, lease, journal, host);
    let sends = Arc::new(AtomicUsize::new(0));
    let result = write_title(&mut session, &mut gate, model, sends.clone(), stop).await;

    // 先等 Gate 交回写者。即使任务失败，也必须从原始位置核查准备日志。
    let retired = gate.retire().await.ok_or("写者已移交")?;
    let fault = verify_handoff(retired, original, trusted, floor, &data, &control)?;
    verify_outcome(&session, sends.load(Ordering::Relaxed), result, fault)
}

// 离线适配器在任何输出前报告不可用，由原调用的预算决定是否重试。
struct Offline(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        match input.context.messages.as_slice() {
            [Message::User(change)] => Ok(json!({"change": change})),
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, _: &Value, _: &ai::Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Err(CallError::Unavailable)
    }
}

struct Headline;
#[async_trait::async_trait]
impl Product for Headline {
    fn revision(&self) -> String {
        REVISION.into()
    }
    fn instructions(&self) -> String {
        "生成简短的更新标题。".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "无可用工具".into(),
            failed: true,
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

struct Silent;
#[async_trait::async_trait]
impl Interaction for Silent {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Demo {
    let (source, policy) = Source::pair(APPROVED);
    let lease = policy.lease().ok_or("授权已关闭")?;
    let stop = ai::Cancellation::new();
    let token = stop.clone();
    let thread = std::thread::Builder::new()
        .spawn(move || Worker::run(|worker| task(worker, source, lease, token)))?;
    let mut work = tokio::task::spawn_blocking(move || thread.join());
    let result = match tokio::time::timeout(Duration::from_secs(30), &mut work).await {
        Ok(result) => result,
        Err(_) => {
            stop.cancel();
            eprintln!("已请求取消，仍须等待交接。");
            work.await
        }
    };
    policy.revoke().await;
    result?.map_err(|_| "工作线程异常，临时证据可能已失")??
}
