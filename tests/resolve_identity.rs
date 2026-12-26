//! 通过公开接口验证调用身份及中断后的核实。所有执行均为本地计数。
use loushang::{
    agent::{Exit, Failure, Limits, Report},
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Confirmation, Disposition, Entry, Error, ForkPoint, Session,
        SessionDirectory, State, governance::*,
    },
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

fn directory() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn binding(session: &str) -> Binding {
    Binding {
        product: "notes".into(),
        workspace: "local".into(),
        session: session.into(),
        model: model().id().to_string(),
    }
}

fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn call(id: &str, value: u8) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: "save".into(),
        arguments: json!({"value":value}),
    }
}

fn batch(p: &dyn Product, calls: &[ToolCall]) -> Action {
    Action::Assistant {
        text: "".into(),
        calls: calls.iter().map(|c| call_key(p, c).unwrap()).collect(),
    }
}

fn begin() -> Action {
    Action::Begin {
        prompt: "save".into(),
    }
}

#[derive(Default)]
struct Notes {
    entered: Vec<String>,
    uncertain_second: bool,
}

#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "save".into()
    }
    fn revision(&self) -> String {
        "notes.v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "save".into(),
            description: "save".into(),
            parameters: json!({"type":"object"}),
        }]
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        Request::Approval {
            summary: "save test note".into(),
            version: call_key(self, c).unwrap(),
        }
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        v: &str,
        t: &Cancellation,
    ) -> Result<Outcome, Failure> {
        assert_eq!(v, call_key(self, c).unwrap());
        assert!(!t.is_cancelled());
        self.entered.push(c.id.clone());
        if self.uncertain_second && self.entered.len() == 2 {
            return Err(Failure::Unresolved);
        }
        Ok(Outcome {
            content: "saved".into(),
            failed: false,
        })
    }
}

#[derive(Default)]
struct Owner {
    approved: usize,
    batch: Vec<String>,
}
#[async_trait::async_trait]
impl Interaction for Owner {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, e: &Entry) {
        if let Action::Assistant { calls, .. } = &e.action {
            self.batch.clone_from(calls);
        }
    }
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        let Action::Propose { call, .. } = &e.action else {
            panic!()
        };
        assert!(self.batch.contains(call));
        self.approved += 1;
        Some(true)
    }
}

fn run<'s>(s: &'s mut Session, p: &'s mut Notes, ui: &'s mut Owner) -> Run<'s> {
    Run {
        session: s,
        product: p,
        ui,
        approval_timeout: Duration::from_secs(30),
    }
}

#[test]
fn duplicate_in_batch_is_atomic_and_opaque_names_remain_distinct() {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("a")).unwrap();
    let p = Notes::default();
    s.apply("q", begin()).unwrap();
    let mixed = batch(&p, &[call("new", 0), call("same", 1), call("same", 2)]);
    assert_eq!(s.apply("r", mixed), Err(Error::Conflict));
    assert!(s.since(1).unwrap().is_empty());
    let mut corrected = batch(&p, &[call("new", 0), call("same", 1)]);
    let Action::Assistant { calls, .. } = &mut corrected else {
        panic!()
    };
    calls.extend(["local.one".to_owned(), "local.two".to_owned()]);
    assert!(!s.apply("r", corrected).unwrap().permits_execution());
}

#[tokio::test]
async fn changed_arguments_cannot_obtain_another_approval() {
    verify_manual(false).await;
}

#[tokio::test]
async fn changed_arguments_after_restart() {
    verify_manual(true).await;
}

async fn verify_manual(reopen: bool) {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("a")).unwrap();
    let mut p = Notes::default();
    let mut ui = Owner::default();
    let mut conflict = false;
    for n in 1..=2 {
        if n == 1 || reopen {
            s.apply(&format!("q{n}"), begin()).unwrap();
        }
        let c = call("same", n);
        let action = batch(&p, std::slice::from_ref(&c));
        let op = format!("r{n}");
        match s.apply(&op, action.clone()) {
            Ok(r) => {
                assert!(r.fresh && !r.permits_execution());
                let old = s.apply(&op, action).unwrap();
                assert_eq!(old.sequence, r.sequence);
                assert!(!old.fresh && !old.permits_execution());
                ui.committed(&s.since(r.sequence - 1).unwrap()[0]);
                run(&mut s, &mut p, &mut ui)
                    .handle(&c, &Cancellation::new())
                    .await
                    .unwrap();
            }
            Err(Error::Conflict) if n == 2 => conflict = true,
            other => panic!("{other:?}"),
        }
        if n == 1 && reopen {
            drop(s);
            s = Session::open(dir.path(), binding("a")).unwrap();
        }
    }
    println!(
        "manual reopen={reopen} conflict={conflict} fresh approvals={} executions={}",
        ui.approved,
        p.entered.len()
    );
    assert_eq!(ui.approved, 1);
    assert_eq!(p.entered, ["same"]);
    assert!(conflict);
    let at = s.since(0).unwrap().len();
    assert_eq!(
        s.apply("r1", batch(&p, &[call("same", 2)])),
        Err(Error::Conflict)
    );
    let old = s.apply("r1", batch(&p, &[call("same", 1)])).unwrap();
    assert_eq!(old.sequence, 2);
    assert!(!old.fresh && !old.permits_execution());
    assert_eq!(s.since(0).unwrap().len(), at);
}

#[test]
fn branch_and_independent_session_do_not_inherit_protocol_ids() {
    let dir = directory();
    let p = Notes::default();
    let mut a = Session::open(dir.path(), binding("a")).unwrap();
    a.apply("q", begin()).unwrap();
    a.apply("r", batch(&p, &[call("same", 1)])).unwrap();
    a.apply("stop", Action::Interrupt).unwrap();
    drop(a);
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let mut b = source
        .fork(&source.summary("a").unwrap(), ForkPoint::Tip, "b")
        .unwrap();
    let mut c = Session::open(dir.path(), binding("c")).unwrap();
    for s in [&mut b, &mut c] {
        s.apply("q", begin()).unwrap();
        assert!(s.apply("r", batch(&p, &[call("same", 2)])).unwrap().fresh);
    }
}

#[derive(Clone, Copy, Debug)]
enum Case {
    Duplicate,
    Incomplete,
    Interrupted,
    Budget,
    Exact,
    Unknown,
    Changed,
    Repeat,
    Large,
}

struct Script(Case, Arc<AtomicUsize>);
#[async_trait::async_trait]
impl ai::Adapter for Script {
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Ok(json!(matches!(
            r.context.messages.last(),
            Some(ai::Message::Tool { .. })
        )))
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        use ai::{CallError, Part, Stop};
        self.1.fetch_add(1, SeqCst);
        if body == true && !matches!(self.0, Case::Repeat) {
            out.emit(Part::Text("done".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let count = match self.0 {
            Case::Large => 1,
            Case::Unknown => 3,
            _ => 2,
        };
        for index in 0..count {
            let id = match (self.0, index) {
                (Case::Repeat, 0) if body == true => "new".into(),
                (Case::Repeat, 1) if body == true => "op0".into(),
                (Case::Duplicate, _) => "op0".to_string(),
                (Case::Changed, 0) => "new".to_string(),
                (Case::Changed, 1) => "op0".to_string(),
                _ => format!("op{index}"),
            };
            out.emit(Part::ToolStart {
                index,
                id,
                name: "save".into(),
            })
            .await?;
            let fragment = match (self.0, index) {
                (Case::Incomplete, 1) => "{".to_owned(),
                (Case::Large, _) => json!({"v":vec![0;65532]}).to_string(),
                _ => json!({"value":index}).to_string(),
            };
            out.emit(Part::Arguments { index, fragment }).await?;
        }
        if matches!(self.0, Case::Interrupted) {
            return Err(CallError::Protocol);
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

fn turn(case: Case, count: Arc<AtomicUsize>) -> Turn {
    let mut t = Turn::new(model());
    t.limits = Limits {
        turns: 2,
        tools: match case {
            Case::Budget => 1,
            Case::Repeat => 4,
            Case::Unknown => 3,
            _ => 2,
        },
    };
    t.options = ai::CallOptions::with_adapter(Script(case, count));
    t
}

#[tokio::test]
async fn driver_rejects_whole_batches_and_stops_on_unknown_or_limit() {
    use Case::*;
    let protocol = Exit::Failed(Failure::Model(ai::CallError::Protocol));
    for (case, exit, tools, turns, sends, results) in [
        (Duplicate, protocol.clone(), 0, 1, 1, 0),
        (Incomplete, protocol.clone(), 0, 1, 1, 0),
        (Interrupted, protocol, 0, 1, 1, 0),
        (Budget, Exit::Budget, 0, 1, 1, 0),
        (Exact, Exit::Complete, 2, 2, 2, 2),
        (Repeat, Exit::Failed(Failure::Duplicate), 2, 2, 2, 2),
        (Unknown, Exit::Failed(Failure::Unresolved), 2, 1, 1, 1),
        (
            Large,
            Exit::Failed(Failure::Model(ai::CallError::Limit)),
            1,
            2,
            1,
            1,
        ),
    ] {
        let dir = directory();
        let mut s = Session::open(dir.path(), binding("a")).unwrap();
        let mut p = Notes {
            uncertain_second: matches!(case, Unknown),
            ..Default::default()
        };
        let mut ui = Owner::default();
        let count = Arc::new(AtomicUsize::new(0));
        let Start::Finished(r) = run(&mut s, &mut p, &mut ui)
            .start("op", "save", turn(case, count.clone()))
            .await
            .unwrap()
        else {
            panic!()
        };
        println!(
            "{case:?} {r:?} sends={} approved={} executions={:?}",
            count.load(SeqCst),
            ui.approved,
            p.entered
        );
        assert_eq!(r, Report { turns, tools, exit });
        assert_eq!(p.entered.len(), usize::from(tools));
        assert_eq!(ui.approved, usize::from(tools));
        assert_eq!(count.load(SeqCst), sends);
        drop(s);
        let mut s = Session::open(dir.path(), binding("a")).unwrap();
        let log = s.since(0).unwrap();
        if matches!(case, Repeat) {
            assert_eq!(
                log.iter()
                    .filter(|e| matches!(e.action, Action::Assistant { .. }))
                    .count(),
                1
            );
            assert_eq!(p.entered, ["op0", "op1"]);
        }
        let batch = log.iter().find_map(|e| {
            if let Action::Assistant { calls, .. } = &e.action {
                Some(calls)
            } else {
                None
            }
        });
        let confirmed = log
            .iter()
            .filter_map(|e| {
                if let Action::Result {
                    call,
                    failed: false,
                    ..
                } = &e.action
                {
                    Some(call)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(confirmed.len(), results);
        if tools == 0 {
            assert!(batch.is_none());
        } else {
            let batch = batch.unwrap();
            assert_eq!(
                batch.len(),
                match case {
                    Large => 1,
                    Unknown => 3,
                    _ => 2,
                }
            );
            assert!(confirmed.iter().zip(batch).all(|(a, b)| *a == b));
            if matches!(case, Unknown) {
                assert_eq!(s.state(), &State::Unresolved(batch[1].clone()));
                assert_eq!(p.entered, ["op0", "op1"]);
            }
        }
        assert!(matches!(
            run(&mut s, &mut p, &mut ui)
                .start("op", "save", turn(case, count.clone()))
                .await,
            Ok(Start::Replayed(1))
        ));
        assert_eq!(count.load(SeqCst), sends);
        assert_eq!(p.entered.len(), usize::from(tools));
        if matches!(case, Exact) {
            let Start::Finished(next) = run(&mut s, &mut p, &mut ui)
                .start("next", "save", turn(Changed, count.clone()))
                .await
                .unwrap()
            else {
                panic!()
            };
            assert_eq!(next.exit, Exit::Failed(Failure::Duplicate));
            assert_eq!(next.tools, 0);
            assert_eq!(p.entered.len(), 2);
            assert_eq!(ui.approved, 2);
            assert_eq!(count.load(SeqCst), 3);
        }
    }
}

fn interrupted(s: &mut Session, label: &str) -> (Confirmation, Action, String) {
    let call = call(label, 1);
    let p = Notes::default();
    let key = call_key(&p, &call).unwrap();
    s.apply(label, begin()).unwrap();
    s.apply(&format!("{label}/batch"), batch(&p, &[call]))
        .unwrap();
    let proposal = s
        .apply(
            &format!("{label}/proposal"),
            Action::Propose {
                call: key.clone(),
                summary: "save offline".into(),
                version: key.clone(),
                expires: 10,
            },
        )
        .unwrap();
    let decision = Action::Decide {
        proposal: proposal.sequence,
        approve: true,
        version: key.clone(),
        now: 1,
    };
    assert!(
        s.apply(&format!("{label}/approve"), decision.clone())
            .unwrap()
            .permits_execution()
    );
    let executor = s.take_execution().unwrap();
    assert!(matches!(s.take_execution(), Err(Error::State)));
    s.recover().unwrap();
    // The local executor never receives a launch. Only its reporting handle survives.
    (executor.confirm(Disposition::NotStarted), decision, key)
}

#[tokio::test]
async fn old_proof_never_settles_another_intent_even_on_the_same_writer() {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("same")).unwrap();
    let (a, _, aid) = interrupted(&mut s, "A");
    let note = Action::Note {
        note: "checked A".into(),
    };
    assert_eq!(
        s.apply(
            "legacy",
            Action::Resolve {
                note: "checked A".into()
            }
        ),
        Err(Error::Denied)
    );
    s.apply("note", note.clone()).unwrap();
    assert_eq!(s.state(), &State::Unresolved(aid));
    assert_eq!(s.apply("B", begin()), Err(Error::State));
    let a_ack = s.reconcile("settle/A", &a).unwrap();
    assert_eq!(a_ack.sequence, 7);
    assert!(a_ack.fresh && !a_ack.permits_execution());
    let (b, approval, bid) = interrupted(&mut s, "B");
    let retry = s.reconcile("settle/A", &a).unwrap();
    assert_eq!(retry.sequence, 7);
    assert!(!retry.fresh && !retry.permits_execution());
    assert_eq!(s.reconcile("settle/A", &b), Err(Error::Conflict));
    assert_eq!(s.reconcile("settle/B", &a), Err(Error::State));
    assert_eq!(
        s.apply(
            "note",
            Action::Note {
                note: "changed".into()
            }
        ),
        Err(Error::Conflict)
    );
    assert!(!s.apply("note", note).unwrap().fresh);
    assert_eq!(s.state(), &State::Unresolved(bid.clone()));
    let count = Arc::new(AtomicUsize::new(0));
    let mut p = Notes::default();
    let mut ui = Owner::default();
    assert!(matches!(
        run(&mut s, &mut p, &mut ui)
            .start("new", "go", turn(Case::Exact, count.clone()))
            .await,
        Err(Failure::Policy)
    ));
    assert_eq!(count.load(SeqCst), 0);
    assert!(p.entered.is_empty());
    assert!(s.since(12).unwrap().is_empty());
    println!(
        "A retry=#{} B unresolved, new sends=0 executions=0",
        retry.sequence
    );
    // Lost response after commit. Drop the writer and query before retry.
    s.reconcile("settle/B", &b).unwrap();
    drop(s);
    let snap = Session::inspect(dir.path(), &binding("same"))
        .unwrap()
        .unwrap();
    let e = snap.find("settle/B").unwrap();
    assert_eq!(e.sequence, 13);
    assert_eq!(
        e.action,
        Action::Settled {
            decision: 11,
            call: bid,
            outcome: Disposition::NotStarted
        }
    );
    let mut writer = Session::open(dir.path(), binding("same")).unwrap();
    let ack = writer.reconcile("settle/B", &b).unwrap();
    assert!(!ack.fresh && !ack.permits_execution() && ack.sequence == 13);
    assert_eq!(writer.state(), &State::Idle);
    assert!(
        !writer
            .apply("B/approve", approval)
            .unwrap()
            .permits_execution()
    );
    assert!(writer.since(13).unwrap().is_empty());
    assert!(matches!(writer.take_execution(), Err(Error::State)));
    drop(writer);
    let source = SessionDirectory::scan(dir.path()).unwrap();
    let mut fork = source
        .fork(&source.summary("same").unwrap(), ForkPoint::Tip, "copy")
        .unwrap();
    let (_, _, child_id) = interrupted(&mut fork, "B");
    assert_eq!(fork.reconcile("settle/B", &b), Err(Error::Stale));
    assert_eq!(fork.state(), &State::Unresolved(child_id));
    assert!(fork.since(5).unwrap().is_empty());
    println!(
        "B retry=#{} fresh={} old permission=false child=Unresolved",
        ack.sequence, ack.fresh
    );
}

#[test]
fn failed_tail_does_not_reserve_earlier_ids_and_interrupted_calls_stay_used() {
    let dir = directory();
    let mut s = Session::open(dir.path(), binding("a")).unwrap();
    let p = Notes::default();
    s.apply("q", begin()).unwrap();
    s.apply("r", batch(&p, &[call("used", 1), call("tail", 1)]))
        .unwrap();
    s.recover().unwrap();
    drop(s);
    let mut s = Session::open(dir.path(), binding("a")).unwrap();
    s.apply("q2", begin()).unwrap();
    for id in ["used", "tail"] {
        assert_eq!(
            s.apply("r2", batch(&p, &[call("fresh", 2), call(id, 2)])),
            Err(Error::Conflict)
        );
    }
    assert!(s.since(4).unwrap().is_empty());
    assert!(s.apply("r2", batch(&p, &[call("fresh", 2)])).unwrap().fresh);
}

#[path = "resolve_identity/supplement.rs"]
mod supplement;

#[path = "resolve_identity/faults.rs"]
mod faults;
