//! 仅限本机的一份合成履约。进程内夹具保管意图和确认，私有日志写在临时目录。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part},
    harness::{
        Binding, Entry, SessionDirectory,
        context::window::{Capacity, CapacityError, Count, Room, Window, estimate_text, guard},
        governance::*,
        inputs::{self, Change, Lane},
        model_input::{
            Projection,
            archive::Checkpoint,
            gate::{
                Assembly, Authority, CallReport, Evidence, Fault, Gate, Mount, Observation,
                Purpose, Refusal, Site, Source, Worker,
            },
            journal,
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
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

pub type ResultBox<T = ()> = Result<T, Box<dyn std::error::Error>>;
const LOG: [u8; 32] = [4; 32];
const ASSIGNED: Assembly = Assembly {
    profile: [3; 32],
    mount_profile: [3; 32],
    mount: Mount {
        graph: [2; 32],
        runtime: [5; 32],
        generation: 1,
    },
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode {
    Complete,
    LostConfirm,
    IntentOnly,
    LostAuthority,
    FollowUp,
    LostResult,
    MissingNotice,
    Interrupted,
    #[cfg(test)]
    LostTail,
}

impl Mode {
    fn expected_bindings(self) -> usize {
        match self {
            Self::Interrupted => 1,
            #[cfg(test)]
            Self::LostTail => 1,
            _ => 2,
        }
    }
}

struct Desk;

#[derive(Default)]
struct Ui {
    lose_result: bool,
    #[cfg(test)]
    tail: Option<std::path::PathBuf>,
    disconnected: bool,
}
impl Ui {
    fn for_job(mode: Mode, _sessions: &tempfile::TempDir) -> Self {
        Self {
            lose_result: mode == Mode::LostResult,
            #[cfg(test)]
            tail: (mode == Mode::LostTail).then(|| _sessions.path().join("stock.inputs")),
            disconnected: false,
        }
    }
}

#[async_trait::async_trait]
impl Product for Desk {
    fn revision(&self) -> String {
        "inventory-1".into()
    }
    fn instructions(&self) -> String {
        "只查库存".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "count".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        }]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "十二本".into(),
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
impl Interaction for Ui {
    fn verify(&self) -> Result<(), Failure> {
        if self.disconnected {
            Err(Failure::Policy)
        } else {
            Ok(())
        }
    }
    fn committed(&mut self, entry: &Entry) {
        #[cfg(test)]
        if entry.sequence == 4
            && let Some(tail) = self.tail.take()
        {
            std::fs::rename(&tail, tail.with_extension("held")).unwrap();
        }
        if self.lose_result && matches!(entry.action, loushang::harness::Action::Finish { .. }) {
            self.disconnected = true;
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

#[derive(Default, Clone)]
struct Offline {
    confirmed: Arc<AtomicUsize>,
    sent: Arc<AtomicUsize>,
}
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, req: ai::Request<'_>) -> Result<Value, CallError> {
        match req.context.messages.as_slice() {
            [Message::User(q)] if q == "查库存" => Ok(json!([q])),
            [
                Message::User(q),
                Message::Assistant(a),
                Message::Tool {
                    id,
                    content,
                    failed: false,
                },
                Message::User(u),
            ] if a.calls.len() == 1 && a.calls[0].id == *id && u == "带单位" => {
                Ok(json!([q, id, content, u]))
            }
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        let n = self.sent.fetch_add(1, SeqCst) + 1;
        if self.confirmed.load(SeqCst) != n {
            return Err(CallError::Recording);
        }
        match n {
            1 => {
                out.emit(Part::ToolStart {
                    index: 0,
                    id: "stock".into(),
                    name: "count".into(),
                })
                .await?;
                out.emit(Part::Arguments {
                    index: 0,
                    fragment: "{}".into(),
                })
                .await?;
                out.emit(Part::End(ai::Stop::ToolUse)).await
            }
            2 => Err(CallError::Unavailable),
            3 => {
                out.emit(Part::Text("十二本".into())).await?;
                out.emit(Part::End(ai::Stop::Complete)).await
            }
            _ => Err(CallError::InvalidInput),
        }
    }
}

fn admit(scope: Scope, origin: &Origin) -> ResultBox<rebuild::Readback> {
    let mut ledger = Ledger::new(scope.clone())?;
    let root = ledger.accept(Admission {
        operation: "accept".into(),
        work: WorkId {
            scope,
            id: "inventory".into(),
        },
        target: "shelf".into(),
        revision: 1,
        batch: "today".into(),
        binding: "fixed".into(),
        method: "lookup".into(),
        method_revision: 1,
        steps: vec![Step {
            id: "count".into(),
            role: "reader".into(),
        }],
        origins: vec![origin.clone()],
    })?;
    let evidence = ledger.capture(&root)?;
    Ok(rebuild::Readback::open(&evidence.mark, &evidence.bytes)?)
}

struct AuthorityForJob {
    source: Source,
    binding: Binding,
    model: ai::Model,
    origin: Origin,
    sample: Option<Sample>,
    reports: Vec<CallReport>,
    book: Book,
    mode: Mode,
    confirmed: Arc<AtomicUsize>,
}
impl AuthorityForJob {
    fn open(mode: Mode, source: Source, offline: &Offline) -> ResultBox<(Self, rebuild::Readback)> {
        let (model, binding, origin, work) = task()?;
        let host = AuthorityForJob {
            source,
            binding,
            model,
            origin,
            sample: None,
            reports: vec![],
            book: Book::new(&work)?,
            mode,
            confirmed: offline.confirmed.clone(),
        };

        Ok((host, work))
    }
}

impl Authority for AuthorityForJob {
    fn source(&self) -> &Source {
        &self.source
    }
    fn observe(&self, s: &Sampling<'_>) -> Result<Evidence, Refusal> {
        if s.binding != &self.binding
            || s.model != &self.model
            || s.begin != 1
            || s.product_revision != Desk.revision()
        {
            return Err(Refusal::Policy);
        }
        let purpose = match (self.reports.len(), s.round, s.head) {
            (0, 1, 1) => Purpose::Main,
            (1, 2, 4) => Purpose::ToolContinuation,
            _ => return Err(Refusal::Policy),
        };
        Ok(Evidence {
            purpose,
            assembly: ASSIGNED,
            registration: ASSIGNED.mount,
        })
    }
    fn bind(&mut self, s: Sampling<'_>, _: Evidence) -> Result<Site, Refusal> {
        let key = Site::new([s.round as u8; 32])?;
        self.sample =
            Some(Sample::capture(self.origin.clone(), LOG, key, &s).map_err(|_| Refusal::Policy)?);
        Ok(key)
    }
    fn track(&mut self, report: CallReport) -> Result<(), Refusal> {
        self.reports.push(report);
        Ok(())
    }
    fn intent(&mut self, key: Site, before: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        let sample = self
            .sample
            .as_ref()
            .filter(|s| s.site == key)
            .ok_or(Refusal::Policy)?;
        if self.mode == Mode::LostAuthority && input.attempt() == 2 {
            return Err(Refusal::Policy);
        }
        self.book
            .intent(sample, before, input)
            .map_err(|_| Refusal::Storage)?;
        if self.mode == Mode::IntentOnly && input.attempt() == 2 {
            return Err(Refusal::Storage);
        }
        Ok(())
    }
    fn confirm(&mut self, key: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        if self.mode == Mode::LostConfirm && input.attempt() == 2 {
            return Err(Refusal::Storage);
        }
        self.book
            .confirm(key, at, input)
            .map_err(|_| Refusal::Storage)?;
        self.confirmed.fetch_add(1, SeqCst);
        Ok(())
    }
}

struct Meter;
impl Capacity for Meter {
    fn select(&self, _: &ai::Request<'_>, _: &ai::Prepared<'_>) -> Result<Window, CallError> {
        Ok(Window {
            percent: 100,
            ceiling: None,
        })
    }
    fn count(&self, logical: &ai::Request<'_>) -> Count {
        estimate_text(logical)
    }
    fn checked(
        &self,
        _: &ai::Prepared<'_>,
        _: Result<&Room, CapacityError>,
    ) -> Result<(), CallError> {
        Ok(())
    }
}

// 仅作故障注入。保留准备，但丢弃终局通知。
struct Silent(Arc<dyn ai::Recorder>);
#[async_trait::async_trait]
impl ai::Recorder for Silent {
    async fn record_attempt(
        &self,
        logical: ai::Request<'_>,
        req: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        self.0.record_attempt(logical, req).await
    }
    async fn record(&self, req: ai::Prepared<'_>) -> Result<(), CallError> {
        self.0.record(req).await
    }
}

struct Checked {
    gate: Gate<AuthorityForJob>,
    ordinary: usize,
    follow: usize,
    mode: Mode,
}
impl Recording for Checked {
    fn bind(&mut self, s: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        self.ordinary += 1;
        let mut recorder = self.gate.bind(s)?;
        if self.mode == Mode::MissingNotice && self.ordinary == 2 {
            recorder = Arc::new(Silent(recorder));
        }
        Ok(guard(recorder, Meter))
    }
    fn bind_after_reply(&mut self, s: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        self.follow += 1;
        if s.head != 6 || s.round != 3 {
            return Err(Failure::Storage);
        }
        self.gate.bind_after_reply(s)
    }
}

#[derive(Default)]
pub struct Notices {
    pub reported: usize,
    pub missing: usize,
    pub conflict: usize,
}

fn notices(book: &Book, reports: &[CallReport]) -> Notices {
    let mut count = Notices::default();
    for report in reports {
        let mut rows = book.by_site(LOG, report.site());
        match report.read() {
            Observation::Missing => count.missing += 1,
            Observation::Reported { outcome, .. }
                if rows.next().is_some_and(|r| r.call_id() == outcome.call_id)
                    && rows.all(|r| r.call_id() == outcome.call_id) =>
            {
                count.reported += 1
            }
            _ => count.conflict += 1,
        }
    }
    count
}

pub struct Review {
    pub exit: Result<Exit, Failure>,
    pub budget: Option<(u16, u16)>,
    pub fault: Option<Fault>,
    pub notices: Notices,
    pub follow: usize,
    pub sent: usize,
    pub status: Vec<Status>,
    pub book: Book,
    pub history: journal::Readback,
    pub replies: Vec<Option<u64>>,
    #[cfg(test)]
    pub reports: Vec<CallReport>,
    pub controls: bool,
    pub reopened: bool,
}

fn private() -> ResultBox<tempfile::TempDir> {
    Ok(tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?)
}

fn request(lane: Lane) -> inputs::Request {
    inputs::Request {
        id: format!("{lane:?}"),
        operator: "reader".into(),
        change: Change::Submit {
            lane,
            text: if lane == Lane::Steering {
                "带单位"
            } else {
                "汇总"
            }
            .into(),
            configuration: "one".into(),
        },
    }
}

pub fn exercise(mode: Mode) -> ResultBox<Review> {
    Worker::run(|worker| job(worker, mode))?
}

fn task() -> ResultBox<(ai::Model, Binding, Origin, rebuild::Readback)> {
    let model = ai::Catalog::from_json(include_str!("../../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let binding = Binding {
        session: "stock".into(),
        product: "library".into(),
        workspace: "local".into(),
        model: model.id().to_string(),
    };
    let origin = Origin {
        store: "private".into(),
        session: binding.session.clone(),
        branch: "main".into(),
    };
    let work = admit(
        Scope {
            product: binding.product.clone(),
            workspace: binding.workspace.clone(),
        },
        &origin,
    )?;

    Ok((model, binding, origin, work))
}

fn open_queue(
    sessions: &tempfile::TempDir,
    binding: &Binding,
    mode: Mode,
) -> ResultBox<inputs::Queued> {
    let mut queue = inputs::create_first_with_inputs(
        &SessionDirectory::scan(sessions.path())?,
        binding,
        "open",
        "查库存",
        |_| true,
        |_| Ok(()),
    )?;
    queue.change(request(Lane::Steering))?;
    if mode == Mode::FollowUp {
        queue.change(request(Lane::FollowUp))?;
    }

    Ok(queue)
}

#[cfg(test)]
async fn refuses_reuse(
    queue: &mut inputs::Queued,
    policy: &mut Checked,
    model: &ai::Model,
) -> bool {
    matches!(
        queue.change(request(Lane::Steering)),
        Err(loushang::harness::Error::State)
    ) && matches!(
        queue
            .drive_recorded(
                &mut Desk,
                &mut Ui::default(),
                Duration::from_secs(1),
                Turn::new(model.clone()),
                policy,
                |_| Ok(()),
                |_| Ok(())
            )
            .await,
        Err(Failure::Policy)
    )
}

async fn drive(
    queue: &mut inputs::Queued,
    policy: &mut Checked,
    model: &ai::Model,
    offline: &Offline,
    ui: &mut Ui,
) -> Result<loushang::agent::Report, Failure> {
    let mut turn = Turn::new(model.clone());
    turn.options = ai::CallOptions::with_adapter(offline.clone());
    turn.options.max_attempts = 2;
    turn.options.generation.max_output_tokens = Some(512);
    let interrupted = policy.mode == Mode::Interrupted;
    let (report, view) = queue
        .drive_recorded(
            &mut Desk,
            ui,
            Duration::from_secs(1),
            turn,
            policy,
            |_| {
                if interrupted {
                    Err(Failure::Storage)
                } else {
                    Ok(())
                }
            },
            |_| Ok(()),
        )
        .await?;
    if &view.checkpoint() != queue.checkpoint() {
        return Err(Failure::Storage);
    }
    Ok(report)
}

fn reconcile_queue(
    sessions: &tempfile::TempDir,
    binding: Binding,
    queue: inputs::Queued,
    mode: Mode,
) -> ResultBox<bool> {
    let history = queue.session().since(0)?.to_vec();
    #[cfg(test)]
    assert!(
        matches!(
            loushang::harness::Session::open(sessions.path(), binding.clone()),
            Err(loushang::harness::Error::Busy)
        ),
        "audit lost its writer"
    );
    if !matches!(
        history.last().map(|e| &e.action),
        Some(loushang::harness::Action::Finish { .. })
    ) {
        // 重开未结束的会话可能追加中断。只读比对，不申请新写者。
        same_history(sessions, &binding, &history)?;
        #[cfg(test)]
        assert_eq!(history.len(), if mode == Mode::Interrupted { 3 } else { 4 });
        return Ok(false);
    }
    reopen_finished(sessions, binding, queue, mode, history)?;
    Ok(true)
}

fn reopen_finished(
    sessions: &tempfile::TempDir,
    binding: Binding,
    queue: inputs::Queued,
    mode: Mode,
    history: Vec<Entry>,
) -> ResultBox {
    let mark = queue.checkpoint().clone();
    // 本例仅宿主持有私有目录。先固定两份原件，释放写者后才能取得新的可写句柄。
    drop(queue);
    let (dir, current) = same_history(sessions, &binding, &history)?;
    let mut reopened = dir.prepare_resume(&current)?.resume_at_inputs(&mark)?;
    let view = reopened.inputs()?;
    if reopened.since(0)? != history || view.checkpoint() != mark {
        return Err("重开时进度变化，停止核对".into());
    }
    check_committed(&view, mode)
}

fn same_history(
    sessions: &tempfile::TempDir,
    binding: &Binding,
    history: &[Entry],
) -> ResultBox<(SessionDirectory, loushang::harness::SessionSummary)> {
    let dir = SessionDirectory::scan(sessions.path())?;
    let current = dir.summary(&binding.session)?;
    if current.binding() != binding || dir.preview(&current)?.since(0)? != history {
        return Err("主历史变化".into());
    }
    Ok((dir, current))
}

fn check_committed(view: &inputs::View, mode: Mode) -> ResultBox {
    let mut expected = vec![(4, request(Lane::Steering))];
    if mode == Mode::FollowUp {
        expected.push((6, request(Lane::FollowUp)));
    }
    if !view
        .committed()
        .map(|(n, r)| (n, &r.request))
        .eq(expected.iter().map(|(n, r)| (*n, r)))
    {
        return Err("收录与原单不符".into());
    }
    Ok(())
}

fn find_replies(sessions: &tempfile::TempDir, book: &Book) -> ResultBox<Vec<Option<u64>>> {
    let dir = SessionDirectory::scan(sessions.path())?;
    let snap = dir.preview(&dir.summary("stock")?)?;
    let mut replies = vec![];
    for row in book.attempts() {
        replies.push(row.sample().reply.locate(&snap)?.map(|e| e.sequence));
    }

    Ok(replies)
}

fn audit(
    host: &AuthorityForJob,
    work: &rebuild::Readback,
    history: &journal::Readback,
) -> ResultBox<(Book, Vec<Status>)> {
    let frame = host.book.freeze()?;
    let book = Book::restore(work, frame.seal, &frame.bytes)?;
    let status = book.audit(&[(LOG, history)])?;
    Ok((book, status))
}

struct Logs {
    // 文件句柄先于目录释放。
    data: File,
    control: File,
    sessions: tempfile::TempDir,
    _roots: [tempfile::TempDir; 2],
}
type Audit = (journal::Readback, Book, Vec<Status>, Vec<Option<u64>>);
impl Logs {
    fn reconcile(
        &self,
        floor: Checkpoint,
        host: &AuthorityForJob,
        work: &rebuild::Readback,
    ) -> ResultBox<Audit> {
        let history = journal::inspect(LOG, floor, &self.data, &self.control)?;
        let (book, status) = audit(host, work, &history)?;
        let replies = find_replies(&self.sessions, &book)?;
        Ok((history, book, status, replies))
    }

    fn open() -> ResultBox<(Self, journal::Journal)> {
        let roots = [private()?, private()?];
        let logs = Self {
            sessions: private()?,
            data: File::open(roots[0].path())?,
            control: File::open(roots[1].path())?,
            _roots: roots,
        };
        let journal = journal::Journal::create(LOG, &logs.data, &logs.control)?;
        Ok((logs, journal))
    }
}

async fn job(worker: Worker, mode: Mode) -> ResultBox<Review> {
    let offline = Offline::default();
    let (source, selector) = Source::pair(ASSIGNED);
    let custody = selector.lease().ok_or("无宿主控制权")?;
    let lease = selector.lease().ok_or("未准入")?;
    let (host, work) = AuthorityForJob::open(mode, source, &offline)?;
    let model = host.model.clone();
    let binding = host.binding.clone();
    let (logs, archive) = Logs::open()?;
    let floor = archive.confirmed();
    let mut queue = open_queue(&logs.sessions, &binding, mode)?;
    let mut policy = Checked {
        gate: Gate::new(&worker, lease, archive, host),
        ordinary: 0,
        follow: 0,
        mode,
    };
    let mut ui = Ui::for_job(mode, &logs.sessions);
    let result = drive(&mut queue, &mut policy, &model, &offline, &mut ui).await;
    let budget = result.as_ref().ok().map(|r| (r.turns, r.tools));
    let exit = result.map(|r| r.exit);
    let retired = policy.gate.retire().await.ok_or("交还不明")?;
    let fault = retired.failure;
    let host = retired.authority;
    drop(retired.journal);
    let (history, book, status, replies) = logs.reconcile(floor, &host, &work)?;
    let notices = notices(&book, &host.reports);
    #[cfg(test)]
    assert!(refuses_reuse(&mut queue, &mut policy, &model).await);
    let reopened = reconcile_queue(&logs.sessions, binding, queue, mode)?;
    drop(custody);
    Ok(Review {
        budget,
        fault,
        notices,
        follow: policy.follow,
        sent: offline.sent.load(SeqCst),
        exit,
        status,
        history,
        book,
        replies,
        #[cfg(test)]
        reports: host.reports,
        controls: policy.ordinary == mode.expected_bindings(),
        reopened,
    })
}

#[cfg(test)]
mod single_writer {
    use super::*;

    struct Refuse;
    #[async_trait::async_trait]
    impl ai::Recorder for Refuse {
        async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
            panic!("dual policy reached the recorder")
        }
    }
    impl Recording for Refuse {
        fn bind(&mut self, _: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
            panic!("spent writer reached a new policy")
        }
    }

    #[tokio::test]
    async fn conflicting_recorder_burns_the_first_drive_before_any_callback() -> ResultBox {
        let (model, binding, _, _) = task()?;
        let home = private()?;
        let mut queue = open_queue(&home, &binding, Mode::Complete)?;
        let mark = queue.checkpoint().clone();
        let mut turn = Turn::new(model.clone());
        turn.options.recorder = Some(Arc::new(Refuse));
        let result = queue
            .drive_recorded(
                &mut Desk,
                &mut Ui::default(),
                Duration::from_secs(1),
                turn,
                &mut Refuse,
                |_| panic!("collected"),
                |_| panic!("authorized"),
            )
            .await;
        assert!(matches!(result, Err(Failure::Policy)));
        assert!(queue.checkpoint() == &mark);
        assert_eq!(queue.session().since(0)?.len(), 1);
        let second = queue
            .drive(
                &mut Desk,
                &mut Ui::default(),
                Duration::from_secs(1),
                Turn::new(model),
                |_| panic!("restarted"),
                |_| panic!("authorized"),
            )
            .await;
        assert!(matches!(second, Err(Failure::Policy)));
        Ok(())
    }
}

#[cfg(test)]
mod lifecycle {
    use super::*;
    use tokio::sync::Notify;

    #[derive(Clone, Default)]
    struct Hold(Arc<Notify>);
    #[async_trait::async_trait]
    impl ai::Recorder for Hold {
        async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
            self.0.notify_one();
            std::future::pending().await
        }
    }
    impl Recording for Hold {
        fn bind(&mut self, _: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
            Ok(Arc::new(self.clone()))
        }
    }

    #[tokio::test]
    async fn an_unpolled_drive_has_not_spent_the_writer() -> ResultBox {
        let (model, binding, _, _) = task()?;
        let home = private()?;
        let mut q = open_queue(&home, &binding, Mode::Complete)?;
        drop(q.drive_recorded(
            &mut Desk,
            &mut Ui::default(),
            Duration::from_secs(1),
            Turn::new(model),
            &mut Hold::default(),
            |_| panic!("premature collect"),
            |_| panic!("premature approval"),
        ));
        assert!(q.change(request(Lane::FollowUp))?.fresh);
        Ok(())
    }

    async fn interrupt(cancel: bool) -> ResultBox {
        let (model, binding, _, _) = task()?;
        let home = private()?;
        let mut q = open_queue(&home, &binding, Mode::Complete)?;
        let mut policy = Hold::default();
        let ready = policy.0.clone();
        let mut ui = Ui::default();
        let offline = Offline::default();
        let mut turn = Turn::new(model);
        turn.options = ai::CallOptions::with_adapter(offline.clone());
        let stop = turn.options.cancellation.clone();
        {
            let mut product = Desk;
            let mut attempt = Box::pin(q.drive_recorded(
                &mut product,
                &mut ui,
                Duration::from_secs(1),
                turn,
                &mut policy,
                |_| Ok(()),
                |_| Ok(()),
            ));
            tokio::select! {
                _=ready.notified()=>{},
                _=&mut attempt=>panic!("no preparation"),
            }
            if cancel {
                stop.cancel();
                let (report, _) = attempt.await.map_err(|_| "lost report")?;
                assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
                assert_eq!((report.turns, report.tools), (1, 0));
            }
        }
        assert_eq!(offline.sent.load(SeqCst), 0);
        assert!(matches!(
            q.change(request(Lane::FollowUp)),
            Err(loushang::harness::Error::State)
        ));
        assert!(matches!(
            loushang::harness::Session::open(home.path(), binding),
            Err(loushang::harness::Error::Busy)
        ));
        if !cancel {
            assert_eq!(q.session().since(0)?.len(), 1);
        }
        Ok(())
    }

    #[tokio::test]
    async fn once_started_even_a_dropped_future_cannot_restart() -> ResultBox {
        interrupt(false).await?;
        interrupt(true).await
    }
}

#[cfg(test)]
#[test]
fn same_site_in_a_different_job_does_not_confirm_a_call() -> ResultBox {
    let pending = exercise(Mode::Interrupted)?;
    let finished = exercise(Mode::Complete)?;
    let mismatch = notices(&pending.book, &finished.reports);
    assert_eq!(mismatch.reported, 0);
    assert_eq!(mismatch.conflict, 2);
    Ok(())
}
