//! 与 queue_tools 的真实双工具、队列及离线模型联合核查。
use super::*;
use loushang::agent::Limits;
use loushang::ai::{Recorder, Transport};
use loushang::harness::context::window::{
    Balance, CapacityError, Count, Room, Window, estimate_text,
};
use loushang::harness::context::window::{Capacity, guard};

#[derive(Default)]
struct Trace {
    selected: Vec<u16>,
    ids: Vec<String>,
    stops: Vec<Result<ai::Stop, CallError>>,
    usage: Vec<Option<u64>>,
    checked: Vec<(Count, Balance)>,
    original: Vec<u16>,
    sent: usize,
    finished: Vec<Vec<Transport>>,
    plain: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Full,
    Exact,
    ShrinkRetry,
    Refuse,
    SelectDenied,
    Unknown,
    Changed,
    HeadMismatch,
    More,
}

#[derive(Clone)]
struct Job {
    trace: Arc<Mutex<Trace>>,
    mode: Mode,
    model: Model,
}

impl Capacity for Job {
    fn select(
        &self,
        logical: &ai::Request<'_>,
        prepared: &ai::Prepared<'_>,
    ) -> Result<Window, CallError> {
        assert_eq!(logical.model.id(), prepared.model);
        {
            let mut t = self.trace.lock().unwrap();
            t.selected.push(prepared.attempt);
            t.ids.push(prepared.call_id.into());
        }
        if self.mode == Mode::SelectDenied {
            return Err(CallError::Cancelled);
        }
        let small = self.mode == Mode::ShrinkRetry && prepared.attempt > 1;
        Ok(Window {
            percent: 100,
            ceiling: if self.mode == Mode::Exact {
                Some(520)
            } else {
                small.then_some(512)
            },
        })
    }
    fn count(&self, logical: &ai::Request<'_>) -> Count {
        assert!(self.mode != Mode::SelectDenied);
        match self.mode {
            Mode::Unknown => Count::Unknown,
            // 仅演练替换计量器及恰好装满，不代表真实模型的词元数。
            Mode::Exact => Count::Measured(8),
            _ => estimate_text(logical),
        }
    }
    fn checked(
        &self,
        _: &ai::Prepared<'_>,
        result: Result<&Room, CapacityError>,
    ) -> Result<(), CallError> {
        assert!(self.mode != Mode::SelectDenied);
        match result {
            Ok(room) => self
                .trace
                .lock()
                .unwrap()
                .checked
                .push((room.input, room.balance)),
            Err(e) => assert_eq!(e, CapacityError::UnknownInput),
        }
        if self.mode == Mode::Changed {
            Err(CallError::Cancelled)
        } else {
            Ok(())
        }
    }
}

#[async_trait::async_trait]
impl Recorder for Job {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        panic!("绕过了真实逻辑输入")
    }
    async fn record_attempt(
        &self,
        logical: ai::Request<'_>,
        prepared: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        use ai::Adapter;
        assert_eq!(&self.model.prepare(logical)?, prepared.body);
        self.trace.lock().unwrap().original.push(prepared.attempt);
        if self.mode == Mode::Refuse {
            Err(CallError::Recording)
        } else {
            Ok(())
        }
    }
    fn finished(&self, outcome: ai::Outcome<'_>) {
        self.trace
            .lock()
            .unwrap()
            .plain
            .push(outcome.call_id.to_owned())
    }
    fn finished_with_transport(&self, report: ai::Outcome<'_>, attempts: &[Transport]) {
        assert_eq!(report.attempts as usize, attempts.len());
        let mut t = self.trace.lock().unwrap();
        assert_eq!(Some(report.call_id), t.ids.last().map(String::as_str));
        t.stops.push(report.result);
        t.usage.push(report.usage.total);
        t.finished.push(attempts.to_owned());
    }
}

#[async_trait::async_trait]
impl ai::Adapter for Job {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        self.model.prepare(input)
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        let n = {
            let mut trace = self.trace.lock().unwrap();
            trace.sent += 1;
            trace.sent
        };
        if n == 1 {
            out.report_transport(Transport::HttpStatus(503));
            return Err(CallError::Unavailable);
        }
        out.report_transport(Transport::HttpStatus(200));
        out.emit(Part::Usage(ai::Usage {
            total: Some(n as u64 + 50),
            ..Default::default()
        }))
        .await?;
        self.model.send(body, out).await
    }
}

fn setup(mode: Mode) -> (tempfile::TempDir, Binding, Job, Turn) {
    let job = Job {
        mode,
        trace: Arc::default(),
        model: Model::default(),
    };
    let model = ai::Catalog::from_json(include_str!("../../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "stock".into(),
        product: "stock".into(),
        workspace: "local".into(),
        model: model.id().to_string(),
    };
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(job.clone());
    turn.options.max_attempts = 2;
    turn.options.generation.max_output_tokens = Some(512);
    (root, binding, job, turn)
}

struct Ledger {
    binding: Binding,
    model: ai::Model,
    job: Job,
    rounds: Vec<u16>,
}

impl Recording for Ledger {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        if site.binding != &self.binding
            || site.model != &self.model
            || site.product_revision != "inventory-v1"
        {
            return Err(Failure::Policy);
        }
        self.rounds.push(site.round);
        Ok(guard(Arc::new(self.job.clone()), self.job.clone()))
    }
}

#[tokio::test]
async fn bind_once_per_round_and_measure_each_attempt() {
    let (root, binding, job, turn) = setup(Mode::Exact);
    let mut session = loushang::harness::Session::open(root.path(), binding.clone()).unwrap();
    let mut ledger = Ledger {
        binding,
        model: turn.model.clone(),
        job,
        rounds: vec![],
    };
    let mut run = Run {
        session: &mut session,
        product: &mut Stock,
        ui: &mut Counter::default(),
        approval_timeout: Duration::from_secs(1),
    };
    let Start::Finished(report) = run
        .start_recorded("begin", "盘点", turn, &mut ledger)
        .await
        .unwrap()
    else {
        panic!("no sample")
    };
    assert_eq!(report.exit, Exit::Complete);
    assert_eq!(ledger.rounds, [1, 2]);
    let trace = ledger.job.trace.lock().unwrap();
    assert_eq!(trace.original, [1, 2, 1]);
    assert_eq!(
        trace.checked,
        [(Count::Measured(8), Balance::Available(0)); 3]
    );
    assert_eq!(trace.sent, 3);
}

async fn count_stock(mode: Mode) -> (Job, loushang::agent::Report, inputs::View) {
    drive_with(mode, Limits { turns: 3, tools: 2 }).await
}

async fn drive_with(mode: Mode, limits: Limits) -> (Job, loushang::agent::Report, inputs::View) {
    let (root, binding, job, mut turn) = setup(mode);
    let mut queue = inputs::create_first_with_inputs(
        &SessionDirectory::scan(root.path()).unwrap(),
        &binding,
        "begin",
        "盘点",
        |q| q.operator == "editor",
        |_| Ok(()),
    )
    .unwrap();
    turn.options.recorder = Some(guard(Arc::new(job.clone()), job.clone()));
    turn.limits = limits;
    let mut first = request("按件", Lane::Steering);
    let mut second = request("附图", Lane::Steering);
    second.id = "chart".into();
    let expected = [first.clone(), second.clone()];
    if mode == Mode::HeadMismatch {
        first = request("换仓", Lane::Steering);
    }
    queue.change(first).unwrap();
    if mode == Mode::HeadMismatch {
        queue.change(second).unwrap();
    }
    let follow = request("按仓库列出", Lane::FollowUp);
    if mode == Mode::More {
        queue.change(follow.clone()).unwrap();
    }
    let mut ui = Counter::default();
    let (report, view) = queue
        .drive(
            &mut Stock,
            &mut ui,
            Duration::from_secs(1),
            turn,
            |_| Ok(()),
            |item| {
                if (item.turn == Some(1) && expected.contains(&item.request))
                    || (mode == Mode::More && item.request == follow)
                {
                    Ok(())
                } else {
                    Err(Failure::Policy)
                }
            },
        )
        .await
        .unwrap();
    (job, report, view)
}

#[tokio::test]
async fn a_retry_and_a_tool_batch_use_different_counters() {
    let (job, report, view) = count_stock(Mode::Full).await;
    assert_eq!(report.exit, Exit::Complete);
    assert_eq!((report.turns, report.tools), (2, 2));
    assert_eq!(view.committed().count(), 1);
    let trace = job.trace.lock().unwrap();
    assert_eq!(trace.selected, [1, 2, 1]);
    assert_eq!(trace.ids[0], trace.ids[1]);
    assert_ne!(trace.ids[1], trace.ids[2]);
    assert_eq!(trace.stops, [Ok(ai::Stop::ToolUse), Ok(ai::Stop::Complete)]);
    assert_eq!(trace.usage, [Some(52), Some(53)]);
    assert_eq!(trace.original, trace.selected);
    assert_eq!(trace.sent, 3);
    assert_eq!(trace.checked.len(), 3);
    assert_eq!(trace.checked[0], trace.checked[1]);
    let counts = trace
        .checked
        .iter()
        .map(|(c, _)| match c {
            Count::Estimated(n) => *n,
            _ => panic!(),
        })
        .collect::<Vec<_>>();
    assert!(counts[2] > counts[1]);
    assert_eq!(
        trace.finished,
        [
            vec![Transport::HttpStatus(503), Transport::HttpStatus(200)],
            vec![Transport::HttpStatus(200)]
        ]
    );
    let sent = job.model.0.lock().unwrap();
    assert_eq!(
        sent[1].as_array().unwrap().last().unwrap(),
        &json!(["user", "按件"])
    );
}

#[tokio::test]
async fn retry_rechecks_the_window_but_does_not_buy_another_turn() {
    let (job, report, view) = count_stock(Mode::ShrinkRetry).await;
    assert_eq!(
        report.exit,
        Exit::Failed(Failure::Model(CallError::Recording))
    );
    assert_eq!((report.turns, report.tools), (1, 0));
    assert_eq!(view.committed().count(), 0);
    let trace = job.trace.lock().unwrap();
    assert_eq!(trace.selected, [1, 2]);
    assert_eq!(trace.original, [1]);
    assert_eq!(trace.stops, [Err(CallError::Recording)]);
    assert_eq!(trace.usage, [None]);
    assert_eq!(trace.sent, 1);
    assert!(matches!(trace.checked[1].1, Balance::Short(_)));
    assert_eq!(
        trace.finished,
        [vec![Transport::HttpStatus(503), Transport::Unknown]]
    );
}

#[tokio::test]
async fn old_record_cannot_skip_counting_or_hide_the_outcome() {
    let job = Job {
        trace: Arc::default(),
        mode: Mode::Full,
        model: Model::default(),
    };
    let catalog = ai::Catalog::from_json(include_str!("../../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let guard = guard(Arc::new(job.clone()), job.clone());
    let result = guard
        .record(ai::Prepared {
            call_id: "old",
            attempt: 1,
            model: model.id(),
            body: &json!({}),
        })
        .await;
    assert_eq!(result, Err(CallError::Recording));
    guard.finished(ai::Outcome {
        call_id: "old",
        attempts: 1,
        result: Err(CallError::Recording),
        usage: &Default::default(),
    });
    let t = job.trace.lock().unwrap();
    assert!(t.selected.is_empty() && t.original.is_empty());
    assert_eq!(t.plain, ["old"]);
}

#[tokio::test]
async fn failure_in_either_policy_blocks_an_attempt() {
    for mode in [
        Mode::SelectDenied,
        Mode::Unknown,
        Mode::Refuse,
        Mode::Changed,
    ] {
        let (job, report, _) = count_stock(mode).await;
        assert_eq!(
            report.exit,
            Exit::Failed(Failure::Model(CallError::Recording))
        );
        assert_eq!(report.turns, 1);
        let trace = job.trace.lock().unwrap();
        assert_eq!(trace.sent, 0);
        assert_eq!(trace.original.len(), usize::from(mode == Mode::Refuse));
        assert_eq!(trace.finished, [vec![Transport::Unknown]]);
    }
}

#[tokio::test]
async fn a_replaced_head_blocks_both_messages() {
    let (job, report, view) = count_stock(Mode::HeadMismatch).await;
    assert_eq!(report.exit, Exit::Failed(Failure::Policy));
    assert_eq!((report.turns, report.tools), (1, 2));
    assert_eq!(job.trace.lock().unwrap().sent, 2);
    assert_eq!(view.records().len(), 2);
    assert_eq!(view.committed().count(), 0);
}

#[tokio::test]
async fn a_follow_up_requires_a_new_turn() {
    let (job, report, view) = count_stock(Mode::More).await;
    assert_eq!(report.exit, Exit::Complete);
    assert_eq!(report.turns, 3);
    assert_eq!(job.trace.lock().unwrap().sent, 4);
    assert_eq!(view.committed().count(), 2);
}

// 仅验证一个任务的原单保管。两个独立的示例会话分用同一份总额。
// 实际保管人还需核身份、前缀和原件，不能从这些计数还原业务结果。
mod shifts {
    use super::*;
    use std::{
        fs::File,
        io::{Read, Write},
        process::Command,
    };
    const TASK: &str = "inventory-7";
    const TOTAL: Limits = Limits { turns: 3, tools: 2 };
    fn reserve(name: &str, amount: Limits) {
        let mut file = File::create_new(name).unwrap();
        writeln!(file, "{TASK} {} {}", amount.turns, amount.tools).unwrap();
        file.sync_all().unwrap();
    }
    fn read(name: &str) -> Option<Limits> {
        let mut recorded = String::new();
        File::open(name)
            .ok()?
            .take(65)
            .read_to_string(&mut recorded)
            .ok()?;
        if recorded.len() > 64 {
            return None;
        }
        let fields = recorded.split_whitespace().collect::<Vec<_>>();
        let [TASK, turns, tools] = fields[..] else {
            return None;
        };
        Some(Limits {
            turns: turns.parse().ok()?,
            tools: tools.parse().ok()?,
        })
    }
    fn restore() -> Option<Limits> {
        if read("first")? != TOTAL {
            return None;
        }
        let spent = read("first-report")?;
        Some(Limits {
            turns: TOTAL.turns.checked_sub(spent.turns)?,
            tools: TOTAL.tools.checked_sub(spent.tools)?,
        })
    }
    async fn begin() {
        reserve("first", TOTAL);
        let (job, report, _) = drive_with(Mode::ShrinkRetry, TOTAL).await;
        assert_eq!(
            report.exit,
            Exit::Failed(Failure::Model(CallError::Recording))
        );
        // 本机替身证明首次为临时拒绝，第二次被本地计量拒绝，没有工具效果。
        let trace = job.trace.lock().unwrap();
        assert_eq!((trace.sent, trace.original.as_slice()), (1, &[1u16][..]));
        assert_eq!(
            trace.finished,
            [vec![Transport::HttpStatus(503), Transport::Unknown]]
        );
        assert!(matches!(trace.checked[1].1, Balance::Short(_)));
        reserve(
            "first-report",
            Limits {
                turns: report.turns,
                tools: report.tools,
            },
        );
    }
    async fn resume() -> bool {
        let Some(left) = restore() else { return false };
        assert_eq!(left, Limits { turns: 2, tools: 2 });
        reserve("second", left);
        let (job, report, view) = drive_with(Mode::More, left).await;
        assert_eq!(job.trace.lock().unwrap().sent, 3);
        assert_eq!(view.records().len(), 2);
        assert!(view.records()[1].request == request("按仓库列出", Lane::FollowUp));
        assert_eq!(view.committed().count(), 1);
        assert_eq!(report.exit, Exit::Complete);
        assert_eq!(report.turns, left.turns);
        assert_eq!(report.tools, left.tools);
        reserve(
            "second-report",
            Limits {
                turns: report.turns,
                tools: report.tools,
            },
        );
        true
    }
    #[tokio::test]
    async fn one_allowance() {
        const STEP: &str = "LOUSHANG_SYNTHETIC_SHIFT_R26";
        if let Ok(phase) = std::env::var(STEP) {
            assert!(std::env::args().any(|v| v == "--exact"));
            match phase.as_str() {
                "first" => begin().await,
                "second" => assert!(resume().await),
                "lost" => assert!(!resume().await),
                _ => panic!("unknown phase"),
            }
            return;
        }
        let root = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let spawn = |phase: &str| {
            let output = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "metered::shifts::one_allowance"])
                .current_dir(root.path())
                .env_clear()
                .env(STEP, phase)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stdout)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
        };
        spawn("first");
        let raw = root.path().join("first-report");
        let backup = root.path().join("retained");
        std::fs::rename(&raw, &backup).unwrap();
        spawn("lost");
        assert!(!root.path().join("second").exists());
        std::fs::rename(&backup, &raw).unwrap();
        spawn("second");
        assert_eq!(
            std::fs::read_to_string(root.path().join("second-report")).unwrap(),
            "inventory-7 2 2\n"
        );
    }
}
