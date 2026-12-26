//! 离线生成一条更新标题。供应方第一次暂时不可用，重试也要独立确认。
//! 仅有一个受信任务，许可及装配保持不变，使用临时目录、固定标识和内存授权端口。
//! 生产宿主须独立持久保管原路径、来源、采样依据、意图与回执，并串行化撤权。
//! 命令行监督一个专用工作线程。超时后停止受理、请求取消并继续等待交接。
//! 一般错误返回时保留临时目录，线程崩溃时未提供保护。示例没有持久保存找回映射，无法跨重启恢复授权。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part},
    harness::{
        Binding, Entry, Session,
        governance::{Interaction, Outcome, Product, Request, Run, Sampling, Start, Turn},
        model_input::{
            Projection,
            archive::Checkpoint,
            gate::{
                Assembly, Authority, Evidence, Gate, Lease, Mount, Permission, Purpose, Refusal,
                Site, Source, Worker,
            },
            journal::{Journal, inspect},
        },
    },
};
use serde_json::{Value, json};
use std::{
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const SOURCE: [u8; 32] = [13; 32];
const SITE: [u8; 32] = [21; 32];
const CHANGE: &str = "修复大表格滚动时标题遮挡内容的问题。";

#[derive(PartialEq)]
struct Attempt {
    call: String,
    number: u16,
    logical: [u8; 32],
    prepared: [u8; 32],
}
impl From<&Projection> for Attempt {
    fn from(input: &Projection) -> Self {
        Self {
            call: input.call_id().into(),
            number: input.attempt(),
            logical: input.logical_digest(),
            prepared: input.prepared_digest(),
        }
    }
}

// 单个受信会话的只读装配。由装配端给出当前事实，缺失即拒绝。
// 本次授权允许 Profile 刷新，保留创建 Mount 当时的旧指纹。
const MOUNT: Mount = Mount {
    graph: [2; 32],
    runtime: [3; 32],
    generation: 1,
};
const APPROVED: Assembly = Assembly {
    profile: [5; 32],
    mount_profile: [4; 32],
    mount: MOUNT,
};

struct Permit {
    source: Source,
    observed: Option<Evidence>,
    session: Binding,
    model: ai::Model,
    bound: Option<Evidence>,
    last: Checkpoint,
    pending: Option<Attempt>,
    receipts: Vec<(Attempt, Checkpoint)>,
}

impl Permit {
    fn check_bound(&self, site: Site) -> Result<(), Refusal> {
        if self.bound.is_none() || self.bound != self.observed || site.id() != SITE {
            return Err(Refusal::Policy);
        }
        Ok(())
    }
}

impl Authority for Permit {
    fn source(&self) -> &Source {
        &self.source
    }

    fn observe(&self, sample: &Sampling<'_>) -> Result<Evidence, Refusal> {
        if sample.binding != &self.session {
            return Err(Refusal::Policy);
        }
        self.observed.ok_or(Refusal::Policy)
    }

    fn bind(&mut self, site: Sampling<'_>, facts: Evidence) -> Result<Site, Refusal> {
        // 专用于这份新会话的第一轮。后续采样必须另有授权和身份。
        if self.bound.is_some()
            || site.model != &self.model
            || site.product_revision != "headline-v1"
            || (site.begin, site.head, site.round) != (1, 1, 1)
        {
            return Err(Refusal::Policy);
        }
        self.bound = Some(facts);
        Site::new(SITE)
    }

    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        self.check_bound(site)?;
        if before != self.last
            || self.pending.is_some()
            || input.prepared() != json!({"change": CHANGE}).to_string().as_bytes()
            || usize::from(input.attempt()) != self.receipts.len() + 1
            || input.attempt() > 2
        {
            return Err(Refusal::Policy);
        }
        if let Some((first, _)) = self.receipts.first()
            && (first.call != input.call_id() || first.logical != input.logical_digest())
        {
            return Err(Refusal::Policy);
        }
        self.pending = Some(input.into());
        Ok(())
    }

    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        let attempt = Attempt::from(input);
        self.check_bound(site)?;
        if self.pending.as_ref() != Some(&attempt) || at.count != self.last.count + 1 {
            return Err(Refusal::Policy);
        }
        self.receipts.push((attempt, at));
        self.pending = None;
        self.last = at;
        Ok(())
    }
}

// 本地模型只接收一条变更描述，不访问网络。
#[derive(Default)]
struct Offline {
    retried: AtomicBool,
}
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        match input.context.messages.as_slice() {
            [Message::User(change)] => Ok(json!({"change": change})),
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        if !self.retried.swap(true, Ordering::Relaxed) {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("修复滚动时表头遮挡内容的问题".into()))
            .await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

struct Headline;
#[async_trait::async_trait]
impl Product for Headline {
    fn revision(&self) -> String {
        "headline-v1".into()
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
#[derive(Default)]
struct Reader(String);
#[async_trait::async_trait]
impl Interaction for Reader {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, delta: &str) {
        self.0.push_str(delta);
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

type ResultBox = Result<(), Box<dyn std::error::Error + Send + Sync>>;

struct Admission {
    source: Source,
    lease: Lease,
    stop: ai::Cancellation,
}

async fn write_title(
    worker: &Worker,
    admission: Admission,
    sessions: &Path,
    data: &Path,
    control: &Path,
) -> ResultBox {
    let Admission {
        source,
        lease,
        stop,
    } = admission;
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let binding = Binding {
        session: "release".into(),
        product: "headline".into(),
        workspace: "demo".into(),
        model: model.id().to_string(),
    };
    let mut session = Session::open(sessions, binding.clone())?;
    let journal = Journal::create(SOURCE, &File::open(data)?, &File::open(control)?)?;
    let floor = journal.confirmed();
    // 模拟独立会话装配的当前读数。实际产品须从原装配和已提交注册分别读取。
    let observed = Evidence {
        purpose: Purpose::Main,
        assembly: Assembly {
            profile: [5; 32],
            mount_profile: [4; 32],
            mount: MOUNT,
        },
        registration: Mount {
            graph: [2; 32],
            runtime: [3; 32],
            generation: 1,
        },
    };
    let mut gate = Gate::new(
        worker,
        lease,
        journal,
        Permit {
            session: binding,
            model: model.clone(),
            source,
            observed: Some(observed),
            bound: None,
            last: floor,
            pending: None,
            receipts: vec![],
        },
    );
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Offline::default());
    turn.options.max_attempts = 2;
    turn.options.cancellation = stop;
    let mut reader = Reader::default();
    let mut run = Run {
        session: &mut session,
        product: &mut Headline,
        ui: &mut reader,
        approval_timeout: Duration::from_secs(5),
    };
    // 先收回写者，再分别判断记录与主任务。即使受理或收尾出错也要等待。
    let result = run.start_recorded("title", CHANGE, turn, &mut gate).await;
    // 即使模型先结束，原会话也要保留到交接完成。不可在交接前提前返回。
    let held = Session::open(sessions, session.binding().clone()).err();
    let retired = gate.retire().await.ok_or("写者已移交")?;
    if held != Some(loushang::harness::Error::Busy) {
        return Err("无法确认原会话仍独占，请核查原件".into());
    }
    let outcome = match result {
        Ok(Start::Finished(report)) if report.exit == Exit::Complete => Ok(()),
        Ok(Start::Finished(report)) => Err(format!("任务未完成 {:?}", report.exit)),
        Ok(Start::Replayed(_)) => Err("任务已受理，请查原记录".to_owned()),
        Err(error) => Err(format!("会话需核查 {error:?}")),
    };
    if let Some(fault) = retired.failure {
        let status = outcome.err().unwrap_or_else(|| "任务已完成".into());
        return Err(format!("{status}，记录故障 {fault:?}，保留原件核查，不补发").into());
    }
    outcome?;

    let entries = session.since(0)?.to_vec();
    let binding = session.binding().clone();
    drop(session);
    let reopened = Session::open(sessions, binding)?;
    if entries.is_empty() || reopened.since(0)? != entries {
        return Err("交接后重开的记录不符，请核查原件".into());
    }

    let permit = retired.authority;
    drop(retired.journal);
    let history = inspect(SOURCE, floor, &File::open(data)?, &File::open(control)?)?;
    if permit.bound != Some(observed)
        || history.observed() != permit.last
        || permit.receipts.len() != 2
    {
        return Err("准备批次与回执不符".into());
    }
    for (expected, at) in permit.receipts {
        let saved = history.read(at)?;
        if saved.site() != SITE || Attempt::from(saved.input()) != expected {
            return Err("请核查采样来源和尝试记录".into());
        }
    }
    println!("{}。已核实两次本地准备，远端送达需另外核实。", reader.0);
    Ok(())
}

async fn task(worker: Worker, admission: Admission) -> ResultBox {
    let private = || {
        tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
    };
    let (sessions, data, control) = (private()?, private()?, private()?);
    let result = write_title(
        &worker,
        admission,
        sessions.path(),
        data.path(),
        control.path(),
    )
    .await;
    if result.is_err() {
        // 只在本机受信终端展示恢复位置。不得转发至共享日志。
        eprintln!(
            "请保管私有目录并核实原件 {:?} {:?} {:?}",
            sessions.keep(),
            data.keep(),
            control.keep()
        );
    }
    result
}

// 到期只能要求停止。即使同步回调仍未退出，也不能把超时报告为撤权生效。
async fn supervise(
    policy: &Permission,
    stop: &ai::Cancellation,
    limit: Duration,
    work: impl Future<Output = ResultBox>,
) -> ResultBox {
    let mut work = std::pin::pin!(work);
    match tokio::time::timeout(limit, &mut work).await {
        Ok(result) => {
            policy.revoke().await;
            result
        }
        Err(_) => {
            eprintln!("等待超时，正在请求取消并等待交接。");
            stop.cancel();
            let ((), result) = tokio::join!(policy.revoke(), work);
            result
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ResultBox {
    // 核权后只给任务原授权源和一次准入，许可与取消权由宿主持有。
    let (source, policy) = Source::pair(APPROVED);
    let stop = ai::Cancellation::new();
    let admission = Admission {
        source,
        lease: policy.lease().ok_or("当前许可已停止受理")?,
        stop: stop.clone(),
    };
    let thread =
        std::thread::Builder::new().spawn(move || Worker::run(|worker| task(worker, admission)))?;
    let work = async move {
        tokio::task::spawn_blocking(move || thread.join())
            .await?
            .map_err(|_| "任务线程异常，临时原件可能已失，请独立核查")??
    };
    supervise(&policy, &stop, Duration::from_secs(30), work).await
}

#[tokio::test]
async fn timeout_cancels_and_still_waits_for_the_lease() {
    let (_, policy) = Source::pair(APPROVED);
    let lease = policy.lease().unwrap();
    let stop = ai::Cancellation::new();
    let work = async {
        stop.cancelled().await;
        drop(lease);
        Err("已取消".into())
    };
    let result = supervise(&policy, &stop, Duration::ZERO, work).await;
    assert_eq!(result.unwrap_err().to_string(), "已取消");
    assert!(policy.lease().is_none());
}
