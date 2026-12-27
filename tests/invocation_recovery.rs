//! 从 preparation_gate 的库存场景提取装配。授权者不保留报告，只凭双根和独立回执核对。
//! 目录、意图与回执由测试宿主在内存中关联，模拟独立保管，不验证掉电恢复。
use loushang::{
    agent::{Exit, Failure, Report},
    ai::{self, CallError, Message, Part, Stop, Transport, Usage},
    harness::{
        Action, Binding, Entry, Session, State,
        governance::{
            Interaction, Outcome, Product, Recording, Request, Run, Sampling, Start, Turn,
        },
        model_input::{
            Projection,
            archive::{Archive, Checkpoint},
            gate::{
                Assembly, Authority, Evidence, Fault, Gate, Mount, Purpose, Refusal, Site, Source,
                Worker,
            },
            journal::{self, Error, History, Journal, Revision},
        },
    },
};
use serde_json::{Value, json};
use std::{
    fs::{File, Permissions},
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
    time::Duration,
};

const SOURCE: [u8; 32] = [42; 32];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Bind(u64, u64, u16),
    Prepare(usize),
    Intent(u32, u16),
    Confirm(u32, u16),
    Send,
    Observe,
}
use Event::*;

#[derive(Default, Clone)]
struct Trace(Arc<Mutex<Vec<Event>>>);
impl Trace {
    fn prepared(&self) -> usize {
        let mut events = self.0.lock().unwrap();
        let n = 1 + events.iter().filter(|e| matches!(e, Prepare(_))).count();
        events.push(Prepare(n));
        n
    }

    fn sent(&self) -> usize {
        let mut events = self.0.lock().unwrap();
        events.push(Send);
        events.iter().filter(|e| **e == Send).count()
    }

    fn push(&self, event: Event) {
        self.0.try_lock().unwrap().push(event);
    }
}

struct Attempt {
    site: Site,
    before: Checkpoint,
    at: Option<Checkpoint>,
    call: String,
    number: u16,
    logical: Vec<u8>,
    prepared: Vec<u8>,
}
impl Attempt {
    fn verify(&self, site: Site, input: &Projection) {
        assert!(self.site == site);
        assert_eq!(self.call, input.call_id());
        assert_eq!(self.number, input.attempt());
        assert!(self.logical == input.logical());
        assert!(self.prepared == input.prepared());
    }
}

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

const MAIN: Evidence = Evidence {
    purpose: Purpose::Main,
    assembly: ASSEMBLY,
    registration: MOUNT,
};
struct Audit {
    source: Source,
    session: Binding,
    model: ai::Model,
    trace: Trace,
    stop: Option<Event>,
    bound: Option<Site>,
    attempts: Vec<Attempt>,
}
impl Authority for Audit {
    fn source(&self) -> &Source {
        &self.source
    }
    fn observe(&self, _: &Sampling<'_>) -> Result<Evidence, Refusal> {
        let mut evidence = MAIN;
        if self.trace.0.try_lock().unwrap().contains(&Observe) {
            evidence.purpose = Purpose::ToolContinuation;
        }
        Ok(evidence)
    }
    fn bind(&mut self, sample: Sampling<'_>, _: Evidence) -> Result<Site, Refusal> {
        assert_eq!(sample.binding, &self.session);
        assert!(sample.model == &self.model);
        assert_eq!(sample.product_revision, "stock-v2");
        self.trace
            .push(Bind(sample.begin, sample.head, sample.round));
        let site = Site::new([u8::try_from(sample.round).unwrap(); 32])?;
        self.bound = Some(site);
        Ok(site)
    }
    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        assert!(self.bound == Some(site));
        let event = Intent(before.count, input.attempt());
        self.trace.push(event);
        if self.stop == Some(event) {
            return Err(Refusal::Policy);
        }
        self.attempts.push(Attempt {
            site,
            before,
            at: None,
            call: input.call_id().into(),
            number: input.attempt(),
            logical: input.logical().into(),
            prepared: input.prepared().into(),
        });
        Ok(())
    }

    fn confirm(&mut self, site: Site, at: Checkpoint, input: &Projection) -> Result<(), Refusal> {
        let attempt = self.attempts.last_mut().unwrap();
        attempt.verify(site, input);
        assert!(attempt.at.replace(at).is_none());
        let event = Confirm(at.count, input.attempt());
        self.trace.push(event);
        if self.stop == Some(event) {
            return Err(Refusal::Storage);
        }
        Ok(())
    }
}

struct Inventory;
#[async_trait::async_trait]
impl Product for Inventory {
    fn revision(&self) -> String {
        "stock-v2".into()
    }
    fn instructions(&self) -> String {
        "查询可用件数。".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "stock".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        }]
    }
    fn inspect(&self, call: &ai::ToolCall) -> Request {
        assert_eq!(call.name, "stock");
        assert_eq!(call.arguments, json!({}));
        Request::Observed(Outcome {
            content: "17".into(),
            failed: false,
        })
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        panic!("只读查询无需执行副作用")
    }
}
struct Silent(Trace);
#[async_trait::async_trait]
impl Interaction for Silent {
    fn committed(&mut self, entry: &Entry) {
        if let Action::Observe {
            content,
            failed: false,
            ..
        } = &entry.action
        {
            assert_eq!(entry.sequence, 3);
            assert_eq!(content, "17");
            self.0.push(Observe);
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        panic!("只读查询无需审批")
    }
}

fn stock_usage() -> Usage {
    Usage {
        input: Some(11),
        output: Some(3),
        cache_read: Some(0),
        ..Default::default()
    }
}

struct Supplier(Trace, Option<Event>, Pathway);
#[async_trait::async_trait]
impl ai::Adapter for Supplier {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        if self.1 == Some(Prepare(self.0.prepared())) {
            return Err(CallError::Unsupported);
        }
        match input.context.messages.last() {
            Some(Message::User(question)) => Ok(json!({"ask": question})),
            Some(Message::Tool {
                content,
                failed: false,
                ..
            }) => Ok(json!({"stock": content})),
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        // 在发送入口记下每次调用，包括返回临时错误的调用。
        let number = self.0.sent();
        if self.2.triple() {
            return third_try(number, out).await;
        }
        if number <= 2 {
            assert_eq!(body, &json!({"ask":"还有几件？"}));
            if number == 1 {
                out.report_transport(Transport::HttpStatus(503));
                return Err(CallError::Unavailable);
            }
            out.report_transport(Transport::Response);
            out.emit(Part::ToolStart {
                index: 0,
                id: "lookup".into(),
                name: "stock".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            out.emit(Part::Usage(stock_usage())).await?;
            out.emit(Part::End(Stop::ToolUse)).await
        } else {
            assert_eq!(body, &json!({"stock":"17"}));
            // 传输证据不一致，逻辑调用仍有唯一终态，且本次没有用量。
            out.report_transport(Transport::HttpStatus(200));
            out.report_transport(Transport::HttpStatus(206));
            out.emit(Part::Text("17 件".into())).await?;
            out.emit(Part::End(Stop::Complete)).await
        }
    }
}

const ORDER: &[Event] = &[
    Bind(1, 1, 1),
    Prepare(1),
    Intent(0, 1),
    Confirm(1, 1),
    Send,
    Prepare(2),
    Intent(1, 2),
    Confirm(2, 2),
    Send,
    Observe,
    Bind(1, 3, 2),
    Prepare(3),
    Intent(2, 1),
    Confirm(3, 1),
    Send,
];

fn private() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

struct Handoff {
    data: tempfile::TempDir,
    control: tempfile::TempDir,
    floor: Revision,
    tip: Revision,
    attempts: Vec<Attempt>,
    report: Report,
    failure: Option<Fault>,
}

async fn exercise(worker: &Worker, stop: Option<Event>) -> Handoff {
    scenario(worker, stop, Pathway::Stock).await
}
async fn scenario(worker: &Worker, stop: Option<Event>, mode: Pathway) -> Handoff {
    let (source, permit) = Source::pair(ASSEMBLY);
    let lease = permit.lease().unwrap();
    let (sessions, data, control) = (private(), private(), private());
    let journal = Journal::create_tracked(SOURCE, &open_root(&data), &open_root(&control)).unwrap();
    let floor = journal.revision().unwrap();
    assert_eq!(floor.number, 0);
    assert_eq!(floor.prepared, journal.confirmed());
    assert_eq!(floor.prepared.count, 0);
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let binding = Binding {
        session: "warehouse".into(),
        product: "inventory".into(),
        workspace: "shop".into(),
        model: model.id().to_string(),
    };
    let mut session = Session::open(sessions.path(), binding.clone()).unwrap();
    let trace = Trace::default();
    let mut gate = Gate::new(
        worker,
        lease,
        journal,
        Audit {
            source,
            stop,
            bound: None,
            session: binding,
            model: model.clone(),
            trace: trace.clone(),
            attempts: vec![],
        },
    );
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Supplier(trace.clone(), stop, mode));
    turn.options.max_attempts = if mode.triple() { 3 } else { 2 };
    let mut run = Run {
        session: &mut session,
        product: &mut Inventory,
        ui: &mut Silent(trace.clone()),
        approval_timeout: Duration::from_secs(5),
    };
    let result = run
        .start_recorded("query", "还有几件？", turn, &mut Wire(&mut gate, mode))
        .await;
    let retired = gate.retire().await.unwrap();
    assert!(gate.retire().await.is_none());
    assert_eq!(retired.journal.closure_error(), mode.issue());
    assert_eq!(retired.journal.fenced(), mode.issue().is_some());
    let tip = retired.journal.revision().unwrap();
    assert_eq!(tip.prepared, retired.journal.confirmed());
    drop(retired.journal);
    let Start::Finished(report) = result.unwrap() else {
        panic!("新任务不应重放")
    };
    assert_eq!(session.state(), &State::Idle);
    if mode == Pathway::LostBeforeFollowup || stop == Some(Prepare(3)) {
        assert_saved_tool(&session);
    }
    let expected = mode.expected(stop);
    assert_eq!(trace.0.lock().unwrap().as_slice(), expected);
    assert_eq!(report.tools, u16::from(expected.contains(&Observe)));
    Handoff {
        data,
        control,
        floor,
        tip,
        attempts: retired.authority.attempts,
        report,
        failure: retired.failure,
    }
}

fn open_root(dir: &tempfile::TempDir) -> File {
    File::open(dir.path()).unwrap()
}

impl Handoff {
    fn reopen(&self, batches: u32, terminals: u32) -> History {
        let data = open_root(&self.data);
        let control = open_root(&self.control);
        let history = journal::inspect_tracked(SOURCE, self.floor, &data, &control).unwrap();
        assert!(history.observed() == self.tip);
        assert_eq!(self.tip.number, batches + terminals);
        assert_eq!(self.tip.prepared.count, batches);
        let inputs = history.preparations();
        assert_eq!(inputs.observed(), self.tip.prepared);
        assert_eq!(self.attempts.len(), batches as usize);
        let mut before = self.floor.prepared;
        for attempt in &self.attempts {
            assert_eq!(attempt.before, before);
            let at = attempt.at.unwrap();
            assert_eq!(inputs.position(before.count + 1), Some(at));
            let snapshot = inputs.read(at).unwrap();
            attempt.verify(Site::new(snapshot.site()).unwrap(), snapshot.input());
            before = at;
        }
        assert_eq!(before, self.tip.prepared);
        assert_eq!(
            history.outcome(self.floor.prepared).err(),
            Some(Error::Diverged)
        );
        history
    }
}

fn check_call(
    history: &History,
    group: &[Attempt],
    number: u32,
    result: Result<Stop, CallError>,
    facts: &[Transport],
    usage: Usage,
) -> Revision {
    let positions: Vec<_> = group.iter().map(|a| a.at.unwrap()).collect();
    let last = *positions.last().unwrap();
    let revision = history.outcome(last).unwrap().unwrap().revision();
    assert_eq!(revision.prepared, last);
    assert_eq!(revision.number, number);
    // 按每一笔独立位置反查，同一采样应得到同一完整终态。
    for attempt in group {
        let terminal = history.outcome(attempt.at.unwrap()).unwrap().unwrap();
        assert!(terminal.revision() == revision);
        assert_eq!(terminal.preparations(), positions);
        let outcome = terminal.outcome();
        assert_eq!(outcome.call_id, attempt.call);
        assert_eq!(outcome.result, result);
        assert_eq!(outcome.usage, &usage);
        assert_eq!(usize::from(outcome.attempts), facts.len());
        assert_eq!(terminal.attempts(), facts);
    }
    revision
}

#[test]
fn retries_share_one_closure_then_the_tool_continuation_gets_its_own() {
    let handoff = Worker::run(|worker| async move { exercise(&worker, None).await }).unwrap();
    assert_eq!(handoff.report.exit, Exit::Complete);
    assert_eq!(handoff.failure, None);
    let history = handoff.reopen(3, 2);
    let (first, next) = handoff.attempts.split_at(2);
    assert_ne!(first[0].call, next[0].call);
    let prior = check_call(
        &history,
        first,
        3,
        Ok(Stop::ToolUse),
        &[Transport::HttpStatus(503), Transport::Response],
        stock_usage(),
    );
    let final_revision = check_call(
        &history,
        next,
        5,
        Ok(Stop::Complete),
        &[Transport::Conflict],
        Usage::default(),
    );
    assert!(final_revision == handoff.tip);
    check_resume(&handoff, prior, &history);
}

const OTHER: [u8; 32] = [43; 32];

fn check_resume(handoff: &Handoff, prior: Revision, history: &History) {
    let data = &open_root(&handoff.data);
    let control = &open_root(&handoff.control);
    let tip = handoff.tip;
    let first = history
        .preparations()
        .read(handoff.attempts[0].at.unwrap())
        .unwrap();
    let mut foreign = Archive::new(OTHER).unwrap();
    let elsewhere = foreign.append(first.site(), first.input()).unwrap();
    // 新来源上该准备合法，排除“输入已重复”碰巧挡住直接写入。
    let (fresh_data, fresh_control) = (private(), private());
    let mut fresh =
        Journal::create_tracked(OTHER, &open_root(&fresh_data), &open_root(&fresh_control))
            .unwrap();
    let empty = fresh.revision();
    assert_eq!(
        fresh.append(first.site(), first.input()).err(),
        Some(Error::Mode)
    );
    assert!(fresh.revision() == empty);
    drop(fresh);
    let mut wrong = tip.prepared;
    wrong.seal[0] ^= 1;
    for at in [
        elsewhere,
        wrong,
        Checkpoint {
            count: 4,
            ..tip.prepared
        },
    ] {
        assert_eq!(history.outcome(at).err(), Some(Error::Diverged));
    }
    assert_eq!(
        journal::inspect_tracked(OTHER, tip, data, control).err(),
        Some(Error::Diverged)
    );
    assert_eq!(
        Journal::resume_tracked(OTHER, tip, data, control).err(),
        Some(Error::Diverged)
    );
    // 旧终态可以当读下界。续写还须验证完整修订，不能仅凭准备位置。
    let later = journal::inspect_tracked(SOURCE, prior, data, control).unwrap();
    assert!(later.observed() == tip);
    let mut damaged = tip;
    damaged.seal[0] ^= 1;
    assert_eq!(
        journal::inspect_tracked(SOURCE, damaged, data, control).err(),
        Some(Error::Diverged)
    );
    for invalid in [
        handoff.floor,
        prior,
        damaged,
        Revision {
            number: tip.number - 1,
            ..tip
        },
        Revision {
            prepared: wrong,
            ..tip
        },
    ] {
        assert_eq!(
            Journal::resume_tracked(SOURCE, invalid, data, control).err(),
            Some(Error::Diverged)
        );
    }
    let mut writer = Journal::resume_tracked(SOURCE, tip, data, control).unwrap();
    assert_eq!(
        writer.append(first.site(), first.input()).err(),
        Some(Error::Mode)
    );
    assert!(writer.revision() == Some(tip));
    drop(writer);
    assert!(
        journal::inspect_tracked(SOURCE, tip, data, control)
            .unwrap()
            .observed()
            == tip
    );
}

#[test]
fn no_preparation_leaves_no_terminal_even_after_binding() {
    let handoff =
        Worker::run(|worker| async move { exercise(&worker, Some(Prepare(1))).await }).unwrap();
    assert_eq!(
        handoff.report.exit,
        Exit::Failed(Failure::Model(CallError::Unsupported))
    );
    assert_eq!(handoff.failure, None);
    assert!(handoff.tip == handoff.floor);
    handoff.reopen(0, 0);
}

#[test]
fn same_two_transport_slots_can_cover_one_or_two_visible_preparations() {
    Worker::run(|worker| async move {
        for (stop, error, fault, batches) in [
            (Prepare(2), CallError::Unsupported, None, 1),
            (
                Intent(1, 2),
                CallError::Recording,
                Some(Fault::Intent(Refusal::Policy)),
                1,
            ),
            (
                Confirm(2, 2),
                CallError::Recording,
                Some(Fault::Confirm(Refusal::Storage)),
                2,
            ),
        ] {
            let handoff = exercise(&worker, Some(stop)).await;
            assert_eq!(
                handoff.report.exit,
                Exit::Failed(Failure::Model(error.clone()))
            );
            assert_eq!(handoff.failure, fault);
            let history = handoff.reopen(batches, 1);
            let revision = check_call(
                &history,
                &handoff.attempts,
                batches + 1,
                Err(error),
                &[Transport::HttpStatus(503), Transport::Unknown],
                Usage::default(),
            );
            assert!(revision == handoff.tip);
        }
    })
    .unwrap();
}

#[test]
fn even_empty_histories_cannot_be_converted_by_reopening_or_creating_again() {
    let (data, control) = (private(), private());
    let (d, c) = (&open_root(&data), &open_root(&control));
    let writer = Journal::create_tracked(SOURCE, d, c).unwrap();
    let floor = writer.revision().unwrap();
    assert_eq!(
        journal::inspect_tracked(SOURCE, floor, d, c).err(),
        Some(Error::Busy)
    );
    assert_eq!(
        Journal::resume_tracked(SOURCE, floor, d, c).err(),
        Some(Error::Busy)
    );
    drop(writer);
    assert!(Journal::create(SOURCE, d, c).is_err());
    assert_eq!(
        Journal::resume(SOURCE, floor.prepared, d, c).err(),
        Some(Error::Mode)
    );
    assert_eq!(
        journal::inspect(SOURCE, floor.prepared, d, c).err(),
        Some(Error::Mode)
    );
    assert!(Journal::resume_tracked(SOURCE, floor, d, c).is_ok());

    let (data, control) = (private(), private());
    let (d, c) = (&open_root(&data), &open_root(&control));
    let legacy = Journal::create(SOURCE, d, c).unwrap();
    let empty = legacy.confirmed();
    assert!(legacy.revision().is_none());
    assert_eq!(legacy.closure_error(), None);
    drop(legacy);
    assert!(Journal::create_tracked(SOURCE, d, c).is_err());
    assert_eq!(
        journal::inspect_tracked(SOURCE, floor, d, c).err(),
        Some(Error::Mode)
    );
    assert_eq!(
        Journal::resume_tracked(SOURCE, floor, d, c).err(),
        Some(Error::Mode)
    );
    assert!(Journal::resume(SOURCE, empty, d, c).is_ok());
}

#[derive(Clone, Copy, PartialEq)]
enum Pathway {
    Stock,
    LostBeforeFollowup,
    ThirdTry,
    MissingMiddle,
}

impl Pathway {
    fn triple(self) -> bool {
        matches!(self, Self::ThirdTry | Self::MissingMiddle)
    }
    fn issue(self) -> Option<Error> {
        match self {
            Self::LostBeforeFollowup => Some(Error::MissingReport),
            Self::MissingMiddle => Some(Error::Conflict),
            _ => None,
        }
    }
    fn expected(self, stop: Option<Event>) -> &'static [Event] {
        match self {
            Self::Stock => stop.map_or(ORDER, |event| {
                &ORDER[..=ORDER.iter().position(|e| *e == event).unwrap()]
            }),
            Self::LostBeforeFollowup => &ORDER[..12],
            Self::ThirdTry | Self::MissingMiddle => &[
                Bind(1, 1, 1),
                Prepare(1),
                Intent(0, 1),
                Confirm(1, 1),
                Send,
                Prepare(2),
                Intent(1, 2),
                Confirm(2, 2),
                Send,
                Prepare(3),
                Intent(2, 3),
                Confirm(3, 3),
                Send,
            ],
        }
    }
}

// 保留所有实际准备。只在受信记录器边界对终态注入故障。
struct Wire<'a>(&'a mut Gate<Audit>, Pathway);
impl Recording for Wire<'_> {
    fn bind(&mut self, sample: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        let target = self.0.bind(sample)?;
        match self.1 {
            Pathway::Stock | Pathway::ThirdTry => Ok(target),
            _ => Ok(Arc::new(Defective(target, self.1))),
        }
    }
}

struct Defective(Arc<dyn ai::Recorder>, Pathway);
#[async_trait::async_trait]
impl ai::Recorder for Defective {
    async fn record(&self, request: ai::Prepared<'_>) -> Result<(), CallError> {
        self.0.record(request).await
    }
    async fn record_attempt(
        &self,
        r: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        self.0.record_attempt(r, p).await
    }
    fn finished_with_transport(&self, mut out: ai::Outcome<'_>, facts: &[Transport]) {
        if self.1 == Pathway::MissingMiddle {
            let [first, _, third] = facts else {
                panic!("expected three transport slots")
            };
            out.attempts = 2;
            self.0.finished_with_transport(out, &[*first, *third]);
        }
    }
}

async fn third_try(number: usize, out: &ai::Output) -> Result<(), CallError> {
    if number < 3 {
        out.report_transport(Transport::HttpStatus(if number == 1 { 503 } else { 502 }));
        return Err(CallError::Unavailable);
    }
    out.report_transport(Transport::Response);
    out.emit(Part::Text("17 件".into())).await?;
    out.emit(Part::End(Stop::Complete)).await
}

#[test]
fn three_attempts_require_the_middle_preparation_as_well_as_both_ends() {
    for mode in [Pathway::ThirdTry, Pathway::MissingMiddle] {
        let h = Worker::run(|worker| async move { scenario(&worker, None, mode).await }).unwrap();
        // 终态收尾与业务结果独立。不能把成功回复补作终态。
        assert_eq!(h.report.exit, Exit::Complete);
        assert_eq!(h.failure, None);
        let history = h.reopen(3, u32::from(mode == Pathway::ThirdTry));
        if mode == Pathway::ThirdTry {
            let rev = check_call(
                &history,
                &h.attempts,
                4,
                Ok(Stop::Complete),
                &[
                    Transport::HttpStatus(503),
                    Transport::HttpStatus(502),
                    Transport::Response,
                ],
                Usage::default(),
            );
            assert!(h.tip == rev);
        } else {
            for row in &h.attempts {
                assert!(history.outcome(row.at.unwrap()).unwrap().is_none());
            }
        }
    }
}

#[test]
fn lost_terminal_prevents_the_following_intent_but_not_a_tool_already_observed() {
    let h =
        Worker::run(
            |worker| async move { scenario(&worker, None, Pathway::LostBeforeFollowup).await },
        )
        .unwrap();
    assert_eq!(
        h.report.exit,
        Exit::Failed(Failure::Model(CallError::Recording))
    );
    assert_eq!(h.report.tools, 1);
    assert_eq!(h.failure, Some(Fault::Journal(Error::MissingReport)));
    let history = h.reopen(2, 0);
    assert!(history.outcome(h.tip.prepared).unwrap().is_none());
}

fn assert_saved_tool(session: &Session) {
    let saved = session.since(0).unwrap();
    let mut replies = saved
        .iter()
        .filter(|e| matches!(e.action, Action::Assistant { .. }));
    assert_eq!(replies.next().unwrap().sequence, 2);
    assert!(replies.next().is_none());
    let action = &saved.iter().find(|e| e.sequence == 3).unwrap().action;
    assert!(matches!(action,Action::Observe{content,failed:false,..} if content=="17"));
}
#[test]
fn failure_before_the_following_intent_still_drains_the_first_call_on_retirement() {
    let h = Worker::run(|w| async move { exercise(&w, Some(Prepare(3))).await }).unwrap();
    assert_eq!(
        h.report.exit,
        Exit::Failed(Failure::Model(CallError::Unsupported))
    );
    assert_eq!(h.failure, None);
    let history = h.reopen(2, 1);
    let first = check_call(
        &history,
        &h.attempts,
        3,
        Ok(Stop::ToolUse),
        &[Transport::HttpStatus(503), Transport::Response],
        stock_usage(),
    );
    assert!(h.tip == first);
}
