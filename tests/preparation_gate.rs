//! 受信宿主、实际会话和双根。只替换外部授权服务与模型供应方。
use loushang::{
    agent::{Exit, Failure, Report},
    ai::{self, CallError, Message, Part},
    harness::{
        Action, Binding, Entry, Session, State,
        governance::{Interaction, Outcome, Product, Request, Run, Sampling, Start, Turn},
        model_input::{
            Projection,
            archive::Checkpoint,
            gate::{
                Assembly, Authority, Evidence, Fault, Gate, Mount, Purpose, Refusal, Site, Source,
                Worker,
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
    Intent(u32, u16),
    Confirm(u32, u16),
    Send,
    Observe,
}
use Event::*;

#[derive(Default, Clone)]
struct Trace(Arc<Mutex<Vec<Event>>>);
impl Trace {
    fn sent(&self) -> usize {
        let mut events = self.0.lock().unwrap();
        events.push(Send);
        events.iter().filter(|e| **e == Send).count()
    }

    fn push(&self, event: Event) {
        self.0.lock().unwrap().push(event);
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
}

struct Audit {
    change: Change,
    source: Source,
    observed: Evidence,
    retained: Vec<(Site, Evidence)>,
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
        if self.change != Change::LoseBinding {
            self.retained.push((site, evidence));
        }
        Ok(site)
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

struct Supplier(Trace);
#[async_trait::async_trait]
impl ai::Adapter for Supplier {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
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
                return Err(CallError::Unavailable);
            }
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
            out.emit(Part::End(ai::Stop::ToolUse)).await
        } else {
            assert_eq!(body, &json!({"stock":"17"}));
            out.emit(Part::Text("17 件".into())).await?;
            out.emit(Part::End(ai::Stop::Complete)).await
        }
    }
}

const ORDER: &[Event] = &[
    Bind(1, 1, 1),
    Intent(0, 1),
    Confirm(1, 1),
    Send,
    Intent(1, 2),
    Confirm(2, 2),
    Send,
    Observe,
    Bind(1, 3, 2),
    Intent(2, 1),
    Confirm(3, 1),
    Send,
];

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
    let open = |dir: &tempfile::TempDir| File::open(dir.path()).unwrap();
    let journal = Journal::create(SOURCE, &open(&data), &open(&control)).unwrap();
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
            session: binding,
            model: model.clone(),
            trace: trace.clone(),
            reject,
            attempts: vec![],
        },
    );
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Supplier(trace.clone()));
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
    let prefix = if change == Change::LoseBinding {
        &ORDER[..2]
    } else if change == Change::ReplaceRegistration {
        &ORDER[..8]
    } else if observed != MAIN {
        &ORDER[..0]
    } else {
        reject.map_or(ORDER, |(event, _)| {
            &ORDER[..=ORDER.iter().position(|e| *e == event).unwrap()]
        })
    };
    assert_eq!(trace.0.lock().unwrap().as_slice(), prefix);
    assert_eq!(report.tools, u16::from(prefix.contains(&Observe)));
    let batches = prefix.iter().filter(|e| matches!(e, Confirm(..))).count();
    if observed != MAIN {
        assert!(retired.authority.retained.is_empty());
    }
    if change == Change::ReplaceRegistration {
        assert!(retired.authority.retained == [(Site::new([1; 32]).unwrap(), MAIN)]);
    }
    if reject.is_none() && observed == MAIN && change == Change::Stable {
        assert!(
            retired.authority.retained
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
    let attempts = retired.authority.attempts;
    assert_eq!(attempts.len(), batches);
    let end = retired.journal.confirmed();
    assert_eq!(end.count as usize, batches);
    drop(retired.journal);

    // 从最初持有的旧下界重开，核实每次授权看到的位置和两份输入。
    let history = journal::inspect(SOURCE, floor, &open(&data), &open(&control)).unwrap();
    assert!(history.observed() == end);
    // 至少两次提交时，用第一笔独立回执再检查一次，不能把它当成上界。
    if let [first, _, ..] = attempts.as_slice() {
        let earlier = first.at.unwrap();
        let reopened = journal::inspect(SOURCE, earlier, &open(&data), &open(&control)).unwrap();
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
    (report, retired.failure)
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
fn bind_denial_preserves_the_host_reason_and_prior_work() {
    Worker::run(|worker| async move {
        for event in [Bind(1, 1, 1), Bind(1, 3, 2)] {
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
