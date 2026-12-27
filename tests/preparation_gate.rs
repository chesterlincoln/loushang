//! 受信宿主、实际会话和双根。只替换外部授权服务与模型供应方。
use loushang::{
    agent::{Exit, Failure, Report},
    ai::{self, CallError, Message, Part, Stop, Transport, Usage},
    harness::{
        Action, Binding, Entry, Session, State,
        governance::{Interaction, Outcome, Product, Request, Run, Sampling, Start, Turn},
        model_input::{
            Projection,
            archive::Checkpoint,
            gate::{
                Assembly, Authority, CallReport, Evidence, Fault, Gate, Mount, Observation,
                Purpose, Refusal, Site, Source, Worker,
            },
            journal::{self, Journal},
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
    Track(u8),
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
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    Stable,
    LoseBinding,
    ReplaceRegistration,
    FailPreparation(usize),
}

struct Audit {
    change: Change,
    source: Source,
    observed: Evidence,
    retained: Vec<(Site, Evidence)>,
    reports: Vec<CallReport>,
    session: Binding,
    model: ai::Model,
    trace: Trace,
    reject: Option<(Event, Refusal)>,
    attempts: Vec<Attempt>,
}
impl Audit {
    fn decide(&self, event: Event) -> Result<(), Refusal> {
        self.trace.push(event);
        match self.reject {
            Some((target, reason)) if target == event => Err(reason),
            _ => Ok(()),
        }
    }
}
impl Authority for Audit {
    fn source(&self) -> &Source {
        &self.source
    }
    fn observe(&self, _: &Sampling<'_>) -> Result<Evidence, Refusal> {
        // 独立从只读工具的完成事件取用途，不取自待验证的轮次。
        let mut evidence = self.observed;
        if self.trace.0.lock().unwrap().contains(&Observe) {
            evidence.purpose = Purpose::ToolContinuation;
            if self.change == Change::ReplaceRegistration {
                evidence.registration.generation += 1;
            }
        }
        Ok(evidence)
    }
    fn bind(&mut self, sample: Sampling<'_>, evidence: Evidence) -> Result<Site, Refusal> {
        assert_eq!(sample.binding, &self.session);
        assert!(sample.model == &self.model);
        assert_eq!(sample.product_revision, "stock-v2");
        self.decide(Bind(sample.begin, sample.head, sample.round))?;
        let site = Site::new([u8::try_from(sample.round).unwrap(); 32])?;
        self.retained.push((site, evidence));
        Ok(site)
    }

    fn track(&mut self, report: CallReport) -> Result<(), Refusal> {
        let site = report.site();
        assert!(matches!(report.read(), Observation::Missing));
        if self.retained.last().map(|pair| pair.0) != Some(site)
            || self.reports.iter().any(|old| old.site() == site)
            || self.reports.len() >= 2
        {
            return Err(Refusal::Storage);
        }
        self.decide(Track(site.id()[0]))?;
        self.reports.push(report);
        if self.change == Change::LoseBinding {
            // 模拟成功登记后、第一次意图到达前丢失绑定。
            self.retained.clear();
        }
        Ok(())
    }

    fn intent(
        &mut self,
        site: Site,
        before: Checkpoint,
        input: &Projection,
    ) -> Result<(), Refusal> {
        self.decide(Intent(before.count, input.attempt()))?;
        // 端口遗漏了原绑定时不得从当前请求补造意图。
        if !self.retained.iter().any(|(id, _)| *id == site) {
            return Err(Refusal::Storage);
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
        self.decide(Confirm(at.count, input.attempt()))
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

struct Supplier(Trace, Change);
#[async_trait::async_trait]
impl ai::Adapter for Supplier {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        if self.1 == Change::FailPreparation(self.0.prepared()) {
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
    Track(1),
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
    Track(2),
    Prepare(3),
    Intent(2, 1),
    Confirm(3, 1),
    Send,
];

fn verify_reports(audit: &Audit, prefix: &[Event]) {
    let registrations = prefix.iter().filter(|e| matches!(e, Track(_))).count();
    let denied = matches!(prefix.last(), Some(Track(_)));
    assert_eq!(audit.reports.len() + usize::from(denied), registrations);
    if denied {
        assert_eq!(audit.retained.len(), registrations);
    }
    for (index, receipt) in audit.reports.iter().enumerate() {
        assert_eq!(receipt.site().id(), [index as u8 + 1; 32]);
        if index == 0 && prefix.contains(&Observe) {
            verify_call(
                audit,
                receipt,
                &[Transport::HttpStatus(503), Transport::Response],
                Ok(Stop::ToolUse),
                stock_usage(),
            );
        } else if prefix == ORDER {
            verify_call(
                audit,
                receipt,
                &[Transport::Conflict],
                Ok(Stop::Complete),
                Usage::default(),
            );
        } else {
            verify_incomplete_call(audit, receipt, index, prefix);
        }
    }
}

fn verify_incomplete_call(audit: &Audit, receipt: &CallReport, index: usize, prefix: &[Event]) {
    // 第一次准备失败时没有流，重试准备失败时已有流，保留第二次尝试。
    let error = match prefix.last() {
        Some(Prepare(1 | 3)) => {
            assert!(matches!(receipt.read(), Observation::Missing));
            return;
        }
        Some(Prepare(2)) => CallError::Unsupported,
        _ => CallError::Recording,
    };
    let facts: &[Transport] = if index == 0 && prefix.contains(&Prepare(2)) {
        &[Transport::HttpStatus(503), Transport::Unknown]
    } else {
        &[Transport::Unknown]
    };
    verify_call(audit, receipt, facts, Err(error), Usage::default());
}

fn verify_call(
    audit: &Audit,
    receipt: &CallReport,
    expected: &[Transport],
    result: Result<Stop, CallError>,
    usage: Usage,
) {
    for _ in 0..2 {
        let Observation::Reported { outcome, attempts } = receipt.read() else {
            panic!("已建立逻辑调用，缺少有效终态")
        };
        assert!(!outcome.call_id.is_empty());
        for attempt in audit.attempts.iter().filter(|a| a.site == receipt.site()) {
            assert_eq!(attempt.call, outcome.call_id);
        }
        assert_eq!(usize::from(outcome.attempts), expected.len());
        assert_eq!(attempts, expected);
        assert_eq!(outcome.result, result);
        assert_eq!(outcome.usage, &usage);
    }
}

async fn exercise(
    worker: &Worker,
    reject: Option<(Event, Refusal)>,
    observed: Evidence,
) -> (Report, Option<Fault>) {
    exercise_with_change(worker, reject, observed, Change::Stable).await
}

async fn exercise_with_change(
    worker: &Worker,
    reject: Option<(Event, Refusal)>,
    observed: Evidence,
    change: Change,
) -> (Report, Option<Fault>) {
    let (source, permit) = Source::pair(ASSEMBLY);
    let lease = permit.lease().unwrap();
    let private = || {
        tempfile::Builder::new()
            .permissions(Permissions::from_mode(0o700))
            .tempdir()
            .unwrap()
    };
    let (sessions, data, control) = (private(), private(), private());
    let journal = Journal::create(SOURCE, &open_root(&data), &open_root(&control)).unwrap();
    let floor = journal.confirmed();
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
            change,
            observed,
            retained: vec![],
            reports: Vec::with_capacity(2),
            session: binding,
            model: model.clone(),
            trace: trace.clone(),
            reject,
            attempts: vec![],
        },
    );
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Supplier(trace.clone(), change));
    turn.options.max_attempts = 2;
    let mut run = Run {
        session: &mut session,
        product: &mut Inventory,
        ui: &mut Silent(trace.clone()),
        approval_timeout: Duration::from_secs(5),
    };
    let result = run
        .start_recorded("query", "还有几件？", turn, &mut gate)
        .await;
    let held = Session::open(sessions.path(), session.binding().clone());
    assert_eq!(held.err(), Some(loushang::harness::Error::Busy));
    let retired = gate.retire().await.unwrap();
    let Start::Finished(report) = result.unwrap() else {
        panic!("新任务不应重放")
    };
    assert_eq!(session.state(), &State::Idle);
    let entries = session.since(0).unwrap().to_vec();
    assert!(!entries.is_empty());
    let binding = session.binding().clone();
    drop(session);
    let reopened = Session::open(sessions.path(), binding).unwrap();
    assert_eq!(reopened.since(0).unwrap(), entries);
    let prefix = expected_events(change, reject, observed);
    assert_eq!(trace.0.lock().unwrap().as_slice(), prefix);
    assert_eq!(report.tools, u16::from(prefix.contains(&Observe)));
    let batches = prefix.iter().filter(|e| matches!(e, Confirm(..))).count();
    verify_bindings(&retired.authority);
    verify_reports(&retired.authority, prefix);
    let attempts = retired.authority.attempts;
    assert_eq!(attempts.len(), batches);
    let end = retired.journal.confirmed();
    assert_eq!(end.count as usize, batches);
    drop(retired.journal);

    verify_journal(&data, &control, floor, end, &attempts);
    (report, retired.failure)
}

fn expected_events(
    change: Change,
    reject: Option<(Event, Refusal)>,
    observed: Evidence,
) -> &'static [Event] {
    let last = match change {
        Change::LoseBinding => Some(Intent(0, 1)),
        Change::ReplaceRegistration => Some(Observe),
        Change::FailPreparation(n) => Some(Prepare(n)),
        Change::Stable => reject.map(|(event, _)| event),
    };
    if observed != MAIN {
        &ORDER[..0]
    } else {
        last.map_or(ORDER, |event| {
            &ORDER[..=ORDER.iter().position(|e| *e == event).unwrap()]
        })
    }
}

fn verify_bindings(audit: &Audit) {
    if audit.observed != MAIN {
        assert!(audit.retained.is_empty());
    }
    if audit.change == Change::ReplaceRegistration {
        assert!(audit.retained == [(Site::new([1; 32]).unwrap(), MAIN)]);
    }
    if audit.reject.is_none() && audit.observed == MAIN && audit.change == Change::Stable {
        assert!(
            audit.retained
                == [
                    (Site::new([1; 32]).unwrap(), MAIN),
                    (
                        Site::new([2; 32]).unwrap(),
                        Evidence {
                            purpose: Purpose::ToolContinuation,
                            ..MAIN
                        }
                    ),
                ]
        );
    }
}

fn open_root(dir: &tempfile::TempDir) -> File {
    File::open(dir.path()).unwrap()
}

fn verify_journal(
    data: &tempfile::TempDir,
    control: &tempfile::TempDir,
    floor: Checkpoint,
    end: Checkpoint,
    attempts: &[Attempt],
) {
    // 从最初持有的旧下界重开，核实每次授权看到的位置和两份输入。
    let history = journal::inspect(SOURCE, floor, &open_root(data), &open_root(control)).unwrap();
    assert!(history.observed() == end);
    // 至少两次提交时，用第一笔独立回执再检查一次，不能把它当成上界。
    if let [first, _, ..] = attempts {
        let earlier = first.at.unwrap();
        let reopened =
            journal::inspect(SOURCE, earlier, &open_root(data), &open_root(control)).unwrap();
        assert!(reopened.observed() == end);
        assert!(reopened.read(earlier).is_ok());
    }
    let mut previous = floor;
    for (index, attempt) in attempts.iter().enumerate() {
        let at = attempt.at.unwrap();
        assert!(attempt.before == previous);
        assert!(history.position(index as u32 + 1) == Some(at));
        let snapshot = history.read(at).unwrap();
        attempt.verify(Site::new(snapshot.site()).unwrap(), snapshot.input());
        assert_eq!(snapshot.site(), if index < 2 { [1; 32] } else { [2; 32] });
        assert_eq!(attempt.number, [1, 2, 1][index]);
        let logical: Value = serde_json::from_slice(&attempt.logical).unwrap();
        let prepared: Value = serde_json::from_slice(&attempt.prepared).unwrap();
        if index < 2 {
            assert_eq!(attempt.call, attempts[0].call);
            assert!(attempt.logical == attempts[0].logical);
            assert_eq!(logical["messages"][0]["text"], "还有几件？");
            assert_eq!(prepared, json!({"ask":"还有几件？"}));
        } else {
            assert_ne!(attempt.call, attempts[0].call);
            assert_eq!(
                logical["messages"][2],
                json!({"kind":"tool","id":"lookup","content":"17","failed":false})
            );
            assert_eq!(prepared, json!({"stock":"17"}));
        }
        previous = at;
    }
    assert!(previous == end);
}

#[test]
fn retry_and_tool_continuation_each_wait_for_their_own_receipt() {
    Worker::run(|worker| async move {
        let (report, fault) = exercise(&worker, None, MAIN).await;
        assert!(fault.is_none());
        assert_eq!(
            report,
            Report {
                turns: 2,
                tools: 1,
                exit: Exit::Complete
            }
        );
    })
    .unwrap();
}

#[test]
fn bind_or_track_denial_preserves_the_host_reason_and_prior_work() {
    Worker::run(|worker| async move {
        for event in [Bind(1, 1, 1), Bind(1, 3, 2), Track(1), Track(2)] {
            for (reason, failure) in [
                (Refusal::Policy, Failure::Policy),
                (Refusal::Storage, Failure::Storage),
            ] {
                let (report, fault) = exercise(&worker, Some((event, reason)), MAIN).await;
                assert_eq!(report.exit, Exit::Failed(failure));
                assert_eq!(fault, Some(Fault::Bind(reason)));
            }
        }
    })
    .unwrap();
}

#[test]
fn initial_preparation_failure_has_no_terminal_record_but_retry_failure_has_two_slots() {
    Worker::run(|worker| async move {
        for number in [1, 2, 3] {
            let (report, fault) =
                exercise_with_change(&worker, None, MAIN, Change::FailPreparation(number)).await;
            assert!(fault.is_none());
            assert_eq!(
                report.exit,
                Exit::Failed(Failure::Model(CallError::Unsupported))
            );
        }
    })
    .unwrap();
}

#[test]
fn rejected_intent_neither_appends_nor_sends() {
    Worker::run(|worker| async move {
        for event in [Intent(0, 1), Intent(1, 2), Intent(2, 1)] {
            for reason in [Refusal::Policy, Refusal::Storage] {
                let (report, fault) = exercise(&worker, Some((event, reason)), MAIN).await;
                assert_eq!(
                    report.exit,
                    Exit::Failed(Failure::Model(CallError::Recording))
                );
                assert_eq!(fault, Some(Fault::Intent(reason)));
            }
        }
    })
    .unwrap();
}

#[test]
fn rejected_confirmation_keeps_the_new_batch_without_sending() {
    Worker::run(|worker| async move {
        for event in [Confirm(1, 1), Confirm(2, 2), Confirm(3, 1)] {
            for reason in [Refusal::Policy, Refusal::Storage] {
                let (report, fault) = exercise(&worker, Some((event, reason)), MAIN).await;
                assert_eq!(
                    report.exit,
                    Exit::Failed(Failure::Model(CallError::Recording))
                );
                assert_eq!(fault, Some(Fault::Confirm(reason)));
            }
        }
    })
    .unwrap();
}

#[test]
fn reject_unrelated_purpose_profile_mount_or_registration_before_bind_and_send() {
    Worker::run(|worker| async move {
        let mut wrong = [MAIN; 7];
        wrong[0].purpose = Purpose::ToolContinuation;
        wrong[1].assembly.profile = ASSEMBLY.mount_profile;
        wrong[2].assembly.mount_profile = ASSEMBLY.profile;
        wrong[3].assembly.mount.generation += 1;
        wrong[3].registration = wrong[3].assembly.mount;
        wrong[4].registration.graph = [4; 32];
        wrong[5].registration.runtime = [4; 32];
        wrong[6].registration.generation += 1;
        for observed in wrong {
            let (report, fault) = exercise(&worker, None, observed).await;
            assert_eq!(report.exit, Exit::Failed(Failure::Policy));
            assert_eq!(fault, Some(Fault::Bind(Refusal::Policy)));
        }
    })
    .unwrap();
}

#[test]
fn a_missing_binding_blocks_intent_and_a_changed_registration_blocks_tool_continuation() {
    Worker::run(|worker| async move {
        let (report, fault) = exercise_with_change(&worker, None, MAIN, Change::LoseBinding).await;
        assert_eq!(
            report.exit,
            Exit::Failed(Failure::Model(CallError::Recording))
        );
        assert_eq!(fault, Some(Fault::Intent(Refusal::Storage)));

        let (report, fault) =
            exercise_with_change(&worker, None, MAIN, Change::ReplaceRegistration).await;
        assert_eq!(report.exit, Exit::Failed(Failure::Policy));
        assert_eq!(fault, Some(Fault::Bind(Refusal::Policy)));
    })
    .unwrap();
}
