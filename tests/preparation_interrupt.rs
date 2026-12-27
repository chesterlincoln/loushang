//! 真正的 Run 与 AI 回调验证取消和截止。其余误用探针故意保留记录器，
//! 单独检验过期、并发与失联。生产宿主不能外借记录器或跨任务复用门。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Recorder},
    harness::{
        Binding, Entry, Session,
        governance::*,
        model_input::{
            Projection,
            archive::{self, Checkpoint},
            gate::{
                Assembly, Authority, CallReport, Evidence, Fault, Gate, Mount, Observation,
                Permission, Purpose, Refusal, Site, Source, Worker,
            },
            journal::{self, Journal},
        },
    },
};
use serde_json::{Value, json};
use std::{
    fs::{self, File, Permissions},
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Waker},
    time::Duration,
};
use tempfile::TempDir;
use tokio::{sync::oneshot, time::timeout};

const SOURCE: [u8; 32] = [93; 32];

const MOUNT: Mount = Mount {
    graph: [8; 32],
    runtime: [9; 32],
    generation: 7,
};
const ASSEMBLY: Assembly = Assembly {
    profile: [11; 32],
    mount_profile: [10; 32],
    mount: MOUNT,
};

struct Host {
    source: Source,
    permit: Arc<Permission>,
}

impl Default for Host {
    fn default() -> Self {
        let (source, permit) = Source::pair(ASSEMBLY);
        Self {
            source,
            permit: Arc::new(permit),
        }
    }
}

const WAIT: Duration = Duration::from_secs(5);

fn private() -> TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

struct Roots(TempDir, TempDir);

impl Roots {
    fn new() -> (Self, Journal) {
        let roots = Self(private(), private());
        let (data, control) = roots.open();
        let writer = Journal::create(SOURCE, &data, &control).unwrap();
        (roots, writer)
    }

    fn open(&self) -> (File, File) {
        (
            File::open(self.0.path()).unwrap(),
            File::open(self.1.path()).unwrap(),
        )
    }
}

fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

struct Search;

#[async_trait::async_trait]
impl Product for Search {
    fn revision(&self) -> String {
        "v1".into()
    }
    fn instructions(&self) -> String {
        "提取关键词".into()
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
        unreachable!()
    }
}

#[async_trait::async_trait]
impl Interaction for Search {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        unreachable!()
    }
}

#[derive(Default, Clone)]
struct Wire(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl ai::Adapter for Wire {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        Ok(json!({"query":"高铁"}))
    }
    async fn send(&self, _: &Value, _: &ai::Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(CallError::Unavailable)
    }
}

// 宿主持有原会话与装配。Run 返回时，记录任务可能仍在写入。
struct Visit {
    session: Session,
    product: Search,
    ui: Search,
    root: TempDir,
}

impl Visit {
    fn start() -> Self {
        let root = private();
        let binding = Binding {
            session: "travel".into(),
            product: "search".into(),
            workspace: "tickets".into(),
            model: model().id().to_string(),
        };
        Self {
            session: Session::open(root.path(), binding).unwrap(),
            product: Search,
            ui: Search,
            root,
        }
    }

    async fn run(&mut self, recording: &mut dyn Recording, options: ai::CallOptions) -> Exit {
        let mut turn = Turn::new(model());
        turn.options = options;
        let mut run = Run {
            session: &mut self.session,
            product: &mut self.product,
            ui: &mut self.ui,
            approval_timeout: WAIT,
        };
        let Start::Finished(report) = run
            .start_recorded("search", "高铁票", turn, recording)
            .await
            .unwrap()
        else {
            panic!("unexpected replay")
        };
        report.exit
    }

    fn assert_owned(&self) {
        let other = Session::open(self.root.path(), self.session.binding().clone());
        assert_eq!(other.err(), Some(loushang::harness::Error::Busy));
    }

    // 只能在交接后调用。检查原日志，避免意外新建空会话也算通过。
    fn release(self) {
        self.assert_owned();
        let binding = self.session.binding().clone();
        let entries = self.session.since(0).unwrap().to_vec();
        assert!(!entries.is_empty());
        drop(self.session);
        let reopened = Session::open(self.root.path(), binding).unwrap();
        assert_eq!(reopened.since(0).unwrap(), entries);
    }
}

#[derive(Default)]
struct Audit {
    reports: Vec<CallReport>,
    reject_track: Option<Refusal>,
    host: Host,
    unavailable: Option<Refusal>,
    source_reads: AtomicUsize,
    observations: AtomicUsize,
    binds: u8,
    intents: Vec<(Site, Checkpoint, String, u16)>,
    receipts: Vec<Checkpoint>,
    pause: Option<(oneshot::Sender<()>, mpsc::Receiver<()>)>,
    crash: bool,
}

impl Audit {
    fn gate(self, worker: &Worker, journal: Journal) -> Gate<Self> {
        let lease = self.host.permit.lease().unwrap();
        Gate::new(worker, lease, journal, self)
    }

    fn paused() -> (Self, oneshot::Receiver<()>, mpsc::Sender<()>) {
        let (signal, entered) = oneshot::channel();
        let (release, wait) = mpsc::channel();
        (
            Self {
                pause: Some((signal, wait)),
                ..Self::default()
            },
            entered,
            release,
        )
    }
}

impl Authority for Audit {
    fn track(&mut self, report: CallReport) -> Result<(), Refusal> {
        assert!(matches!(report.read(), Observation::Missing));
        if let Some(reason) = self.reject_track.take() {
            return Err(reason);
        }
        self.reports.push(report);
        Ok(())
    }
    fn source(&self) -> &Source {
        self.source_reads.fetch_add(1, Ordering::SeqCst);
        &self.host.source
    }
    fn observe(&self, _: &Sampling<'_>) -> Result<Evidence, Refusal> {
        self.observations.fetch_add(1, Ordering::SeqCst);
        if let Some(reason) = self.unavailable {
            return Err(reason);
        }
        Ok(Evidence {
            purpose: Purpose::Main,
            assembly: ASSEMBLY,
            registration: MOUNT,
        })
    }
    fn bind(&mut self, _: Sampling<'_>, _: Evidence) -> Result<Site, Refusal> {
        self.binds += 1;
        Site::new([self.binds; 32])
    }

    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        self.intents
            .push((site, before, input.call_id().into(), input.attempt()));
        Ok(())
    }

    fn confirm(&mut self, _: Site, at: Checkpoint, _: &Projection) -> Result<(), Refusal> {
        if let Some((signal, wait)) = self.pause.take() {
            signal.send(()).unwrap();
            wait.recv_timeout(2 * WAIT).unwrap();
        }
        assert!(!self.crash, "模拟追加后独立确认崩溃");
        self.receipts.push(at);
        Ok(())
    }
}

// Sampling 由 Run 提供。用预检失败截住后续发送，保留待探测的绑定。
async fn probe(gate: &mut Gate<Audit>) -> Option<Arc<dyn Recorder>> {
    struct Tap<'a>(&'a mut Gate<Audit>, Option<Arc<dyn Recorder>>);
    impl Recording for Tap<'_> {
        fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
            let recorder = self.0.bind(site)?;
            self.1 = Some(recorder.clone());
            Ok(recorder)
        }
    }
    let mut tap = Tap(gate, None);
    let mut options = ai::CallOptions::with_adapter(Wire::default());
    options.max_attempts = 0;
    // 仅在这个误用探针内故意不保留原宿主。没有发出任何准备请求。
    let exit = Visit::start().run(&mut tap, options).await;
    if tap.1.is_some() {
        assert_eq!(exit, Exit::Failed(Failure::Model(CallError::InvalidInput)));
    } else {
        assert!(matches!(
            exit,
            Exit::Failed(Failure::Policy | Failure::Storage)
        ));
    }
    tap.1
}

async fn attempt(
    r: &dyn Recorder,
    model: &ai::Model,
    call_id: &str,
    n: u16,
    prompt: &str,
) -> Result<(), CallError> {
    r.record_attempt(
        ai::Request {
            model,
            context: &ai::Context::user(prompt),
            generation: &ai::Generation::default(),
            streaming: false,
            schema: None,
        },
        ai::Prepared {
            model: model.id(),
            call_id,
            attempt: n,
            body: &json!({"n": n}),
        },
    )
    .await
}

#[test]
fn cancelled_and_expired_calls_never_send_or_release_the_blocked_writer() {
    Worker::run(|worker| async move {
        for cancel in [true, false] {
            let (roots, journal) = Roots::new();
            let floor = journal.confirmed();
            let (authority, entered, release) = Audit::paused();
            let mut gate = authority.gate(&worker, journal);
            let wire = Wire::default();
            let mut options = ai::CallOptions::with_adapter(wire.clone());
            options.max_attempts = 3;
            if !cancel {
                options.timeout = Duration::from_millis(500);
            }
            let token = options.cancellation.clone();
            let interrupt = async {
                entered.await.unwrap();
                if cancel {
                    token.cancel();
                }
            };
            let mut visit = Visit::start();
            let (exit, ()) = timeout(WAIT, async {
                tokio::join!(visit.run(&mut gate, options), interrupt)
            })
            .await
            .unwrap();
            assert_eq!(
                exit,
                Exit::Failed(if cancel {
                    Failure::Cancelled
                } else {
                    Failure::Model(CallError::Timeout)
                })
            );
            assert_eq!(wire.0.load(Ordering::SeqCst), 0);
            let (data, control) = roots.open();
            assert_eq!(
                journal::inspect(SOURCE, floor, &data, &control).unwrap_err(),
                journal::Error::Busy
            );
            visit.assert_owned();
            // 轮询一次并直接丢弃，确认交接本身可以取消。仍阻塞时不能取走写者。
            assert!(
                std::pin::pin!(gate.retire())
                    .as_mut()
                    .poll(&mut Context::from_waker(Waker::noop()))
                    .is_pending()
            );
            assert!(timeout(WAIT, probe(&mut gate)).await.unwrap().is_none());
            visit.assert_owned();
            release.send(()).unwrap();
            let retired = timeout(WAIT, gate.retire()).await.unwrap().unwrap();
            visit.release();
            assert!(matches!(retired.failure, Some(Fault::Interrupted)));
            assert_eq!(retired.authority.binds, 1);
            assert_eq!(retired.authority.intents.len(), 1);
            let (site, before, id, attempt) = &retired.authority.intents[0];
            let [report] = retired.authority.reports.as_slice() else {
                panic!("expected one sampling")
            };
            assert!(report.site() == *site);
            let Observation::Reported { outcome, attempts } = report.read() else {
                panic!("lost terminal")
            };
            assert_eq!(outcome.call_id, id);
            assert_eq!(outcome.attempts, 1);
            assert_eq!(attempts, [ai::Transport::Unknown]);
            assert_eq!(
                outcome.result,
                Err(if cancel {
                    CallError::Cancelled
                } else {
                    CallError::Timeout
                })
            );
            assert!(*before == floor);
            assert_eq!(*attempt, 1);
            let tip = retired.journal.confirmed();
            assert_eq!(tip.count, 1);
            assert!(retired.authority.receipts == [tip]);
            assert!(gate.retire().await.is_none());
            drop(retired.journal);
            let history = journal::inspect(SOURCE, floor, &data, &control).unwrap();
            assert!(history.observed() == tip);
            let snapshot = history.read(tip).unwrap();
            assert!(snapshot.site() == site.id() && snapshot.input().call_id() == id);
            assert_eq!(
                snapshot.input().prepared(),
                serde_json::to_vec(&json!({"query":"高铁"})).unwrap()
            );
            assert_eq!(wire.0.load(Ordering::SeqCst), 0);
        }
    })
    .unwrap();
}

#[test]
fn busy_and_stale_recorders_cannot_interfere_with_the_current_attempt() {
    Worker::run(|worker| async move {
        let (_roots, journal) = Roots::new();
        let (audit, entered, release) = Audit::paused();
        let mut gate = audit.gate(&worker, journal);
        let old = probe(&mut gate).await.unwrap();
        let current = probe(&mut gate).await.unwrap();
        let m = model();
        let refused = Err(CallError::Recording);
        assert_eq!(attempt(&*old, &m, "old", 1, "a").await, refused);
        assert_eq!(
            old.record(ai::Prepared {
                model: m.id(),
                call_id: "old",
                attempt: 1,
                body: &Value::Null
            })
            .await,
            refused
        );
        let competing = async {
            entered.await.unwrap();
            assert_eq!(attempt(&*current, &m, "new", 1, "b").await, refused);
            assert!(probe(&mut gate).await.is_none());
            release.send(()).unwrap();
        };
        let (result, ()) = timeout(WAIT, async {
            tokio::join!(attempt(&*current, &m, "new", 1, "b"), competing)
        })
        .await
        .unwrap();
        result.unwrap();
        attempt(&*current, &m, "new", 2, "b").await.unwrap();
        let retired = gate.retire().await.unwrap();
        assert!(retired.failure.is_none());
        assert_eq!(retired.authority.binds, 2);
        assert_eq!(retired.authority.intents.len(), 2);
        assert_eq!(retired.authority.receipts.len(), 2);
        assert_eq!(retired.journal.confirmed().count, 2);
        assert_eq!(attempt(&*current, &m, "new", 3, "b").await, refused);
        assert!(probe(&mut gate).await.is_none());
        assert!(gate.retire().await.is_none());
    })
    .unwrap();
}

#[test]
fn abandoned_decision_after_the_worker_wakes_its_waiter_is_still_interrupted() {
    Worker::run(|worker| async move {
        // 单次轮询，收到通知后故意不再轮询提交。覆盖工作已完成、
        // AI 尚未取得决定时，状态被下一次 bind 抢走或错记为成功。
        struct Bell(tokio::sync::Notify);
        impl std::task::Wake for Bell {
            fn wake(self: Arc<Self>) {
                self.0.notify_one();
            }
        }
        let (_roots, journal) = Roots::new();
        let (audit, entered, release) = Audit::paused();
        let mut gate = audit.gate(&worker, journal);
        let recorder = probe(&mut gate).await.unwrap();
        let m = model();
        let signal = Arc::new(Bell(tokio::sync::Notify::new()));
        let waker = Waker::from(signal.clone());
        let mut first = Box::pin(attempt(&*recorder, &m, "one", 1, "a"));
        assert!(
            first
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending()
        );
        timeout(WAIT, entered).await.unwrap().unwrap();
        release.send(()).unwrap();
        timeout(WAIT, signal.0.notified()).await.unwrap();
        assert!(probe(&mut gate).await.is_none());
        drop(first);
        assert!(probe(&mut gate).await.is_none());
        let retired = timeout(WAIT, gate.retire()).await.unwrap().unwrap();
        assert!(matches!(retired.failure, Some(Fault::Interrupted)));
        assert_eq!(retired.authority.binds, 1);
        assert_eq!(retired.authority.receipts.len(), 1);
        assert_eq!(retired.journal.confirmed().count, 1);
    })
    .unwrap();
}

#[test]
fn panic_after_append_does_not_send_or_lose_the_writer() {
    Worker::run(|worker| async move {
        let (_roots, journal) = Roots::new();
        let mut gate = Audit {
            crash: true,
            ..Audit::default()
        }
        .gate(&worker, journal);
        let wire = Wire::default();
        let mut visit = Visit::start();
        let exit = timeout(
            WAIT,
            visit.run(&mut gate, ai::CallOptions::with_adapter(wire.clone())),
        )
        .await
        .unwrap();
        assert_eq!(exit, Exit::Failed(Failure::Model(CallError::Recording)));
        assert_eq!(wire.0.load(Ordering::SeqCst), 0);
        assert!(probe(&mut gate).await.is_none());
        let retired = timeout(WAIT, gate.retire()).await.unwrap().unwrap();
        assert!(matches!(retired.failure, Some(Fault::Interrupted)));
        visit.release();
        assert_eq!(retired.journal.confirmed().count, 1);
        assert_eq!(retired.authority.intents.len(), 1);
        assert!(retired.authority.receipts.is_empty());
    })
    .unwrap();
}

#[test]
fn resumed_writer_losing_an_original_stays_fenced_across_handoff() {
    Worker::run(|worker| async move {
        for data_lost in [true, false] {
            let (roots, journal) = Roots::new();
            let floor = journal.confirmed();
            drop(journal);
            let (data, control) = roots.open();
            let journal = Journal::resume(SOURCE, floor, &data, &control).unwrap();
            let mut gate = Audit::default().gate(&worker, journal);
            // 保留旧文件，模拟恢复后其中一侧被同字节、不同对象替换。
            let root = if data_lost { &roots.0 } else { &roots.1 };
            let original = fs::read_dir(root.path())
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path();
            let saved = root.path().join("saved");
            fs::rename(&original, &saved).unwrap();
            fs::copy(&saved, &original).unwrap();

            let wire = Wire::default();
            let mut visit = Visit::start();
            let exit = visit
                .run(&mut gate, ai::CallOptions::with_adapter(wire.clone()))
                .await;
            assert_eq!(exit, Exit::Failed(Failure::Model(CallError::Recording)));
            assert_eq!(wire.0.load(Ordering::SeqCst), 0);
            let retired = gate.retire().await.unwrap();
            visit.release();
            assert!(matches!(
                retired.failure,
                Some(Fault::Journal(journal::Error::Unconfirmed))
            ));
            assert!(retired.journal.fenced());
            assert!(retired.journal.confirmed() == floor);
            assert_eq!(retired.authority.intents.len(), 1);
            assert!(retired.authority.receipts.is_empty());

            // 故意尝试复用已封闭的写者，不能再次取到记录器。
            let mut fenced = Audit::default().gate(&worker, retired.journal);
            assert!(probe(&mut fenced).await.is_none());
            let stopped = fenced.retire().await.unwrap();
            assert!(stopped.journal.fenced());
            assert!(stopped.journal.confirmed() == floor);
            assert!(stopped.authority.intents.is_empty());
        }
    })
    .unwrap();
}

#[test]
fn invalid_first_attempt_or_retry_stops_the_gate_without_appending() {
    Worker::run(|worker| async move {
        let m = model();
        let alternate = ai::Catalog::from_json(
            &include_str!("../data/lab.json").replace("inference.example.org", "other.example.org"),
        )
        .unwrap();
        let moved = alternate.resolve("lab/writer").unwrap();
        assert!(m.id() == moved.id() && &m != moved);
        // 首次跳号、重放、跳号重试、换调用、同 ID 换路由、同调用改逻辑输入。
        for (previous, route, id, n, prompt) in [
            (false, &m, "q", 2, "a"),
            (true, &m, "q", 1, "a"),
            (true, &m, "q", 3, "a"),
            (true, &m, "new", 2, "a"),
            (false, moved, "q", 1, "a"),
            (true, &m, "q", 2, "b"),
        ] {
            let (_roots, journal) = Roots::new();
            let mut gate = Audit::default().gate(&worker, journal);
            let r = probe(&mut gate).await.unwrap();
            if previous {
                attempt(&*r, &m, "q", 1, "a").await.unwrap();
            }
            assert_eq!(
                attempt(&*r, route, id, n, prompt).await,
                Err(CallError::Recording)
            );
            assert_eq!(
                attempt(&*r, &m, "q", if previous { 2 } else { 1 }, "a").await,
                Err(CallError::Recording)
            );
            assert!(probe(&mut gate).await.is_none());
            let retired = gate.retire().await.unwrap();
            if prompt == "b" {
                assert!(matches!(
                    retired.failure,
                    Some(Fault::Journal(journal::Error::Archive(
                        archive::Error::Sequence
                    )))
                ));
            } else {
                assert!(matches!(retired.failure, Some(Fault::Invalid)));
            }
            assert_eq!(retired.authority.receipts.len(), usize::from(previous));
            assert_eq!(retired.journal.confirmed().count, u32::from(previous));
        }
    })
    .unwrap();
}

#[test]
fn missing_or_unrepresentable_logical_input_stops_before_intent() {
    Worker::run(|worker| async move {
        let m = model();
        for missing in [true, false] {
            let (_roots, journal) = Roots::new();
            let mut gate = Audit::default().gate(&worker, journal);
            let r = probe(&mut gate).await.unwrap();
            let prepared = ai::Prepared {
                model: m.id(),
                call_id: "missing",
                attempt: 1,
                body: &Value::Null,
            };
            let decision = if missing {
                r.record(prepared).await
            } else {
                r.record_attempt(
                    ai::Request {
                        model: &m,
                        context: &ai::Context::user("a"),
                        generation: &ai::Generation {
                            temperature: Some(f64::NAN),
                            ..Default::default()
                        },
                        streaming: false,
                        schema: None,
                    },
                    prepared,
                )
                .await
            };
            assert_eq!(decision, Err(CallError::Recording));
            assert!(probe(&mut gate).await.is_none());
            let retired = gate.retire().await.unwrap();
            if missing {
                assert!(matches!(retired.failure, Some(Fault::Invalid)));
            } else {
                assert!(matches!(
                    retired.failure,
                    Some(Fault::Capture(
                        loushang::harness::model_input::Error::Invalid
                    ))
                ));
            }
            assert!(retired.authority.intents.is_empty());
            assert!(retired.authority.receipts.is_empty());
            assert_eq!(retired.journal.confirmed().count, 0);
        }
    })
    .unwrap();
}
#[path = "preparation_interrupt/revocation.rs"]
mod revocation;

#[path = "preparation_interrupt/isolation.rs"]
mod isolation;

#[test]
fn missing_original_facts_cannot_be_substituted_and_zero_site_is_rejected() {
    assert!(matches!(Site::new([0; 32]), Err(Refusal::Policy)));
    Worker::run(|worker| async move {
        for (reason, failure) in [
            (Refusal::Storage, Failure::Storage),
            (Refusal::Policy, Failure::Policy),
        ] {
            let (_roots, journal) = Roots::new();
            let mut gate = Audit {
                unavailable: Some(reason),
                ..Audit::default()
            }
            .gate(&worker, journal);
            let wire = Wire::default();
            let mut visit = Visit::start();
            let exit = visit
                .run(&mut gate, ai::CallOptions::with_adapter(wire.clone()))
                .await;
            let retired = gate.retire().await.unwrap();
            visit.release();
            assert_eq!(exit, Exit::Failed(failure));
            assert_eq!(retired.failure, Some(Fault::Bind(reason)));
            assert_eq!(retired.authority.binds, 0);
            assert_eq!(retired.journal.confirmed().count, 0);
            assert_eq!(wire.0.load(Ordering::SeqCst), 0);
        }
    })
    .unwrap();
}

#[path = "preparation_interrupt/replay.rs"]
mod replay;

#[path = "preparation_interrupt/approval.rs"]
mod approval;

#[test]
fn rejected_registration_stops_rebinding_before_any_authority_callback() {
    Worker::run(|worker| async move {
        for reason in [Refusal::Policy, Refusal::Storage] {
            let (_roots, journal) = Roots::new();
            let mut gate = Audit {
                reject_track: Some(reason),
                ..Audit::default()
            }
            .gate(&worker, journal);
            // 仅首次登记会被授权方拒绝。再次尝试必须由门直接挡住。
            assert!(probe(&mut gate).await.is_none());
            assert!(probe(&mut gate).await.is_none());
            let retired = gate.retire().await.unwrap();
            assert_eq!(retired.failure, Some(Fault::Bind(reason)));
            let audit = retired.authority;
            assert_eq!(audit.source_reads.load(Ordering::SeqCst), 1);
            assert_eq!(audit.observations.load(Ordering::SeqCst), 1);
            assert_eq!(audit.binds, 1);
            assert!(audit.reject_track.is_none());
            assert!(audit.reports.is_empty());
        }
    })
    .unwrap();
}

#[test]
fn maximum_call_id_and_three_attempts_preserve_known_zero_on_repeated_reads() {
    use ai::Transport::{ConnectFailed, HttpStatus, Unknown};
    Worker::run(|worker| async move {
        let (_roots, journal) = Roots::new();
        let mut gate = Audit::default().gate(&worker, journal);
        let recorder = probe(&mut gate).await.unwrap();
        let id = "x".repeat(128);
        let facts = [ConnectFailed, Unknown, HttpStatus(200)];
        let usage = ai::Usage {
            output: Some(0),
            ..Default::default()
        };
        recorder.finished_with_transport(
            ai::Outcome {
                call_id: &id,
                attempts: 3,
                result: Ok(ai::Stop::Complete),
                usage: &usage,
            },
            &facts,
        );
        drop(recorder);
        let retired = gate.retire().await.unwrap();
        assert!(retired.failure.is_none());
        let [report] = retired.authority.reports.as_slice() else {
            panic!("expected one registration")
        };
        for _ in 0..2 {
            let Observation::Reported { outcome, attempts } = report.read() else {
                panic!("missing maximum-length report")
            };
            assert_eq!(outcome.call_id, id);
            assert_eq!(outcome.attempts, 3);
            assert_eq!(attempts, facts);
            assert_eq!(outcome.result, Ok(ai::Stop::Complete));
            assert_eq!(outcome.usage, &usage);
        }
    })
    .unwrap();
}

fn send_notice(r: &dyn Recorder, id: &str, n: u16, attempts: &[ai::Transport]) {
    r.finished_with_transport(
        ai::Outcome {
            call_id: id,
            attempts: n,
            result: Err(CallError::Unavailable),
            usage: &ai::Usage::default(),
        },
        attempts,
    );
}

// 此处仅模拟错误接线。实际记录器由 SDK 独占，不允许宿主自填终局。
#[test]
fn malformed_and_duplicate_notifications_stay_with_the_original_site() {
    use ai::Transport::{HttpStatus, Unknown};
    Worker::run(|worker| async move {
        let (_roots, journal) = Roots::new();
        let mut gate = Audit::default().gate(&worker, journal);
        let missing = probe(&mut gate).await.unwrap();
        let late = probe(&mut gate).await.unwrap();
        let current = probe(&mut gate).await.unwrap();
        missing.finished(ai::Outcome {
            call_id: "old",
            attempts: 1,
            result: Err(CallError::Cancelled),
            usage: &ai::Usage::default(),
        });
        send_notice(&*current, "today", 2, &[HttpStatus(100), HttpStatus(999)]);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| send_notice(&*late, "same", 1, &[Unknown]));
            }
        });
        drop((missing, late, current));
        for (id, n, facts) in bad_reports() {
            let recorder = probe(&mut gate).await.unwrap();
            send_notice(&*recorder, id, n, facts);
        }
        let retired = gate.retire().await.unwrap();
        assert!(retired.failure.is_none());
        assert!(retired.authority.intents.is_empty());
        let reports = retired.authority.reports;
        let [old, repeated, valid, rest @ ..] = reports.as_slice() else {
            panic!("missing registrations")
        };
        assert_eq!(rest.len(), bad_reports().len());
        assert!(matches!(old.read(), Observation::Missing));
        assert!(matches!(repeated.read(), Observation::Conflict));
        for invalid in rest {
            assert!(matches!(invalid.read(), Observation::Conflict));
        }
        assert_eq!(valid.site().id(), [3; 32]);
        for _ in 0..2 {
            let Observation::Reported { outcome, attempts } = valid.read() else {
                panic!("wrong site")
            };
            assert_eq!(outcome.call_id, "today");
            assert_eq!(outcome.result, Err(CallError::Unavailable));
            assert_eq!(attempts, [HttpStatus(100), HttpStatus(999)]);
        }
    })
    .unwrap();
}

fn bad_reports() -> [(&'static str, u16, &'static [ai::Transport]); 9] {
    use ai::Transport::{HttpStatus, Unknown};
    [
        ("", 1, &[Unknown]),
        ("x y", 1, &[Unknown]),
        ("x\0y", 1, &[Unknown]),
        (
            concat!(
                "1234567890123456789012345678901234567890123456789012345678901234",
                "12345678901234567890123456789012345678901234567890123456789012345"
            ),
            1,
            &[Unknown],
        ),
        ("zero", 0, &[]),
        ("big", 4, &[Unknown; 4]),
        ("short", 2, &[Unknown]),
        ("low", 1, &[HttpStatus(99)]),
        ("high", 1, &[HttpStatus(1000)]),
    ]
}
