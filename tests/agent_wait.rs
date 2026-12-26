// 用外部信号控制一个存活会话。模型只接受已提交的上下文。
use InputKind::*;
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::watch;

const A: u8 = 1;
const B: u8 = 2;
#[derive(Default, Clone, Copy)]
struct State {
    terminal: u8,
    lost: u8,
    reclaimed: u8,
    progress: u32,
    steer: bool,
    open: bool,
    pause_cleanup: bool,
    wait_over: Option<&'static str>,
}
type Sent = Arc<Mutex<Vec<String>>>;
#[derive(PartialEq, Eq, Default)]
enum Fault {
    #[default]
    None,
    EmptyWake,
    WaitFailed,
    MailFailed,
    ToolFailed,
    ReceiptFailed,
    CancelFirst,
    CancelAtWake,
    CancelAtReply,
    Lost,
}

struct Session {
    context: Context,
    used: HashSet<String>,
    script: Vec<&'static str>,
    sent: Sent,
    token: Cancellation,
    state: watch::Receiver<State>,
    owed: u8,
    cleanup: u8,
    claimed: u8,
    delivered: u8,
    cleanup_at_exit: Vec<u8>,
    calls: Vec<String>,
    follow: bool,
    steered: bool,
    probes: Vec<InputKind>,
    deliveries: Vec<InputKind>,
    waits: usize,
    closed: Vec<(Report, u8)>,
    stopped: u8,
    fault: Fault,
}

fn line(messages: &[Message]) -> String {
    messages
        .iter()
        .map(|m| match m {
            Message::User(s) | Message::AssistantText(s) => s.clone(),
            Message::Assistant(r) if r.calls.is_empty() => r.text.clone(),
            Message::Assistant(r) => r
                .calls
                .iter()
                .map(|c| c.id.as_str())
                .collect::<Vec<_>>()
                .join("+"),
            Message::Tool { id, content, .. } => format!("{id}:{content}"),
            _ => panic!("unexpected message"),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn setup(script: &[&'static str]) -> (Session, watch::Sender<State>, Cancellation) {
    let mut context = Context::user("task");
    for name in ["a", "b", "hold", "wait", "stop", "bad"] {
        context.tools.push(Tool {
            name: name.into(),
            description: name.into(),
            parameters: json!({"type":"object"}),
        });
    }
    let (tx, state) = watch::channel(State::default());
    let token = Cancellation::new();
    (
        Session {
            context,
            used: HashSet::new(),
            script: script.to_vec(),
            sent: Default::default(),
            token: token.clone(),
            state,
            owed: 0,
            cleanup: 0,
            claimed: 0,
            delivered: 0,
            cleanup_at_exit: vec![],
            calls: vec![],
            follow: true,
            steered: false,
            probes: vec![],
            deliveries: vec![],
            waits: 0,
            closed: vec![],
            stopped: 0,
            fault: Fault::None,
        },
        tx,
        token,
    )
}

struct Wire(&'static str, Sent);
#[async_trait::async_trait]
impl Adapter for Wire {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(json!(line(&r.context.messages)))
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        self.1.lock().unwrap().push(v.as_str().unwrap().to_owned());
        match self.0 {
            "failed" => Err(CallError::OutcomeUnknown),
            "text" | "cut" => {
                out.emit(Part::Text("draft".into())).await?;
                out.emit(Part::End(if self.0 == "cut" {
                    Stop::Length
                } else {
                    Stop::Complete
                }))
                .await
            }
            calls => {
                for (i, id) in calls.split('+').enumerate() {
                    let (name, args) = match id {
                        "wait" | "again" => ("wait", json!({"target":"a"})),
                        "wait_b" => ("wait", json!({"target":"b"})),
                        _ => (id, json!({})),
                    };
                    let index = i as u32;
                    out.emit(Part::ToolStart {
                        index,
                        id: id.into(),
                        name: name.into(),
                    })
                    .await?;
                    out.emit(Part::Arguments {
                        index,
                        fragment: args.to_string(),
                    })
                    .await?;
                }
                out.emit(Part::End(Stop::ToolUse)).await
            }
        }
    }
}

#[async_trait::async_trait]
impl PendingWork for Session {
    async fn wait(&mut self, cancel: &Cancellation) -> Result<(), Failure> {
        self.waits += 1;
        match self.fault {
            Fault::EmptyWake => return Ok(()),
            Fault::WaitFailed => {
                cancel.cancel();
                return Err(Failure::Storage);
            }
            Fault::CancelAtWake => {
                cancel.cancel();
                return Ok(());
            }
            _ => {}
        }
        loop {
            // 在已订阅的接收端标记当前版本。下一次 changed 会检查登记后的变化。
            let s = *self.state.borrow_and_update();
            // 已传达失联而资源仍被占用。不能等第二次终态。
            if self.cleanup & !self.owed != 0 {
                return Err(Failure::Unresolved);
            }
            if s.terminal & self.owed != 0 || s.steer && !self.steered {
                return Ok(());
            }
            tokio::select! {
                _=cancel.cancelled()=>return Err(Failure::Cancelled),
                result=self.state.changed()=>result.map_err(|_| Failure::Unresolved)?,
            }
        }
    }
    async fn settle(&mut self, proposed: &Report, _: &Cancellation) -> Result<(), Failure> {
        self.closed.push((proposed.clone(), self.owed));
        self.cleanup_at_exit.push(self.cleanup);
        assert_eq!(self.claimed, 0);
        let s = *tokio::time::timeout(
            Duration::from_secs(1),
            self.state.wait_for(|s| !s.pause_cleanup),
        )
        .await
        .map_err(|_| Failure::Unresolved)?
        .map_err(|_| Failure::Unresolved)?;
        if self.fault == Fault::Lost {
            return Err(Failure::Unresolved);
        }
        // 每项独立核实。失联的一项保持隔离，其余项目继续收尾。
        let unresolved = self.cleanup & s.lost & !s.reclaimed;
        self.stopped |= self.cleanup & !unresolved;
        self.cleanup = unresolved;
        // 未交付的结果已留在 closed，不能转入下一回合。
        self.owed = 0;
        if unresolved == 0 {
            Ok(())
        } else {
            Err(Failure::Unresolved)
        }
    }
}

#[async_trait::async_trait]
impl Host for Session {
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        if self.cleanup | self.owed == 0 {
            None
        } else {
            Some(self)
        }
    }
    async fn prepare(&mut self, turn: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .unwrap()
            .resolve("deepseek:deepseek-v4-pro")
            .unwrap()
            .clone();
        Ok(Sample {
            model,
            context: self.context.clone(),
            options: CallOptions::with_adapter(Wire(
                self.script[usize::from(turn - 1)],
                self.sent.clone(),
            )),
        })
    }
    async fn commit(&mut self, r: &Reply) -> Result<(), Failure> {
        if r.calls.iter().any(|c| self.used.contains(&c.id)) {
            return Err(Failure::Duplicate);
        }
        self.used.extend(r.calls.iter().map(|c| c.id.clone()));
        self.context.messages.push(r.clone().into());
        if r.stop == Stop::Complete && self.fault == Fault::CancelAtReply {
            self.token.cancel()
        }
        Ok(())
    }
    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        self.calls.push(call.id.clone());
        if self.cleanup & !self.owed != 0 {
            return Err(Failure::Unresolved);
        }
        let mut claim = 0;
        let answer = match call.name.as_str() {
            "a" | "b" => {
                let bit = if call.name == "a" { A } else { B };
                self.owed |= bit;
                self.cleanup |= bit;
                if self.fault == Fault::ReceiptFailed {
                    return Err(Failure::Storage);
                }
                if self.state.borrow().terminal & bit != 0 {
                    claim = bit;
                    if self.state.borrow().lost & bit != 0 {
                        "lost"
                    } else {
                        "done"
                    }
                } else {
                    "live"
                }
            }
            "hold" => {
                tokio::select! {
                    _=cancel.cancelled()=>"cancelled",
                    result=self.state.wait_for(|s|s.open)=>{result.map_err(|_|Failure::Unresolved)?; "paired"},
                }
            }
            "wait" => {
                let bit = match call.arguments["target"].as_str() {
                    Some("a") => A,
                    Some("b") => B,
                    _ => return Err(Failure::Policy),
                };
                if self.owed & bit == 0 {
                    return Err(Failure::Policy);
                }
                let new_steer = |s: &State| s.steer && !self.steered;
                tokio::select! {
                    _=cancel.cancelled()=>(),
                    result=self.state.wait_for(|s|s.terminal&bit!=0 || new_steer(s) || s.wait_over==Some(call.id.as_str()))=>{result.map_err(|_|Failure::Unresolved)?;},
                }
                if self.state.borrow().terminal & bit != 0 {
                    claim = bit;
                    if self.state.borrow().lost & bit != 0 {
                        "lost"
                    } else {
                        "done"
                    }
                } else {
                    "live"
                }
            }
            "stop" => "denied",
            "bad" => return Err(Failure::Policy),
            _ => unreachable!(),
        };
        self.claimed = claim;
        if claim != 0 && self.fault == Fault::ToolFailed {
            self.claimed = 0;
            return Err(Failure::Storage);
        }
        self.context.messages.push(Message::Tool {
            id: call.id.clone(),
            content: answer.into(),
            failed: matches!(answer, "denied" | "lost" | "cancelled"),
        });
        self.confirm_claim();
        if self.fault == Fault::CancelFirst {
            cancel.cancel()
        }
        Ok(if call.name == "stop" {
            Control::Stop
        } else {
            Control::Continue
        })
    }
    async fn accept_input(&mut self, k: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        self.probes.push(k);
        let state = *self.state.borrow();
        match k {
            Mailbox => {
                let claim = state.terminal & self.owed;
                if claim == 0 {
                    return Ok(false);
                }
                self.claimed = claim;
                if self.fault == Fault::MailFailed {
                    self.claimed = 0;
                    return Err(Failure::Storage);
                }
                for (bit, text) in [(A, "mailA"), (B, "mailB")] {
                    if claim & bit != 0 {
                        let message = if state.lost & bit != 0 {
                            format!("{text}-lost")
                        } else {
                            text.to_string()
                        };
                        self.context.messages.push(Message::User(message));
                    }
                }
                self.confirm_claim();
            }
            Steering if state.steer && !self.steered => {
                self.context.messages.push(Message::User("edit".into()));
                self.steered = true;
            }
            FollowUp if self.follow => {
                self.context.messages.push(Message::User("next".into()));
                self.follow = false;
            }
            _ => return Ok(false),
        }
        self.deliveries.push(k);
        Ok(true)
    }
}

impl Session {
    fn confirm_claim(&mut self) {
        let claim = std::mem::take(&mut self.claimed);
        assert_eq!(claim & self.delivered, 0, "duplicate terminal");
        self.delivered |= claim;
        self.owed &= !claim;
        // 普通终态已确认清理，失联仍隔离。
        self.cleanup &= !(claim & !self.state.borrow().lost);
    }
}

fn cap(turns: u16) -> Limits {
    Limits { turns, tools: 5 }
}
fn report(turns: u16, tools: u16, exit: Exit) -> Report {
    Report { turns, tools, exit }
}
async fn until(m: &mut RunMonitor, target: Phase) {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let event = m.next().await.expect("driver ended early");
            if event.phase == target {
                return;
            }
            assert!(
                !matches!(
                    event.phase,
                    Phase::Finished(_) | Phase::InputCommitted(FollowUp)
                ),
                "{event:?}"
            );
        }
    })
    .await
    .expect("lost wake");
}
async fn bounded(f: impl Future<Output = Report>) -> Report {
    tokio::time::timeout(Duration::from_secs(10), f)
        .await
        .expect("driver stuck")
}
#[tokio::test]
async fn progress_never_samples_and_steering_precedes_follow_up() {
    let (mut h, tx, c) = setup(&["a+b", "text", "text", "text", "text"]);
    let sent = h.sent.clone();
    let (driver, mut m) = observe(&mut h, cap(5), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::Waiting).await;
        let initial = m.snapshot();
        assert_eq!((initial.turns, initial.tools), (2, 2));
        for progress in 1..=10 {
            tx.send_modify(|s| s.progress = progress);
            tokio::task::yield_now().await;
            assert_eq!(m.snapshot(), initial);
            assert_eq!(sent.lock().unwrap().len(), 2);
        }
        tx.send_modify(|s| s.steer = true);
        until(&mut m, Phase::InputCommitted(Steering)).await;
        until(&mut m, Phase::Waiting).await;
        assert_eq!(m.snapshot().turns, 3);
        tx.send_modify(|s| s.terminal = A | B);
        until(&mut m, Phase::InputCommitted(Mailbox)).await;
    });
    assert_eq!(r, report(5, 2, Exit::Complete));
    assert_eq!(h.waits, 2);
    assert_eq!(h.deliveries, [Steering, Mailbox, FollowUp]);
    assert_eq!(
        *h.sent.lock().unwrap(),
        [
            "task",
            "task a+b a:live b:live",
            "task a+b a:live b:live draft edit",
            "task a+b a:live b:live draft edit draft mailA mailB",
            "task a+b a:live b:live draft edit draft mailA mailB draft next"
        ]
    );
    assert_eq!(h.probes.iter().filter(|k| **k == FollowUp).count(), 1);
    assert!(h.closed.is_empty());
    assert_eq!(m.snapshot().phase, Phase::Finished(Exit::Complete));
}

#[tokio::test]
async fn mixed_batch_blocks_steering_until_every_call_is_paired() {
    let (mut h, tx, c) = setup(&["a+hold", "text"]);
    let sent = h.sent.clone();
    let (driver, mut m) = observe(&mut h, cap(2), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::ToolDispatched).await;
        until(&mut m, Phase::ToolDispatched).await;
        tx.send_modify(|s| {
            s.steer = true;
            s.terminal = A
        });
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase, Phase::ToolDispatched);
        assert_eq!(sent.lock().unwrap().len(), 1);
        tx.send_modify(|s| s.open = true);
    });
    assert_eq!(r, report(2, 2, Exit::Complete));
    assert_eq!(h.deliveries, [Mailbox, Steering]);
    assert_eq!(
        *h.sent.lock().unwrap(),
        ["task", "task a+hold a:live hold:paired mailA edit"]
    );
    assert!(h.closed.is_empty() && h.follow);
}

#[tokio::test]
async fn explicit_wait_or_mailbox_claims_each_terminal_once() {
    for ready in [true, false] {
        let (mut h, tx, c) = setup(&["a", "wait", "text", "text"]);
        let (driver, mut m) = observe(&mut h, cap(if ready { 3 } else { 4 }), c, EntryPoint::Run);
        let (r, ()) = tokio::join!(biased; bounded(driver), async {
            until(&mut m, Phase::ToolDispatched).await;
            until(&mut m, Phase::ToolDispatched).await;
            tx.send_modify(|s| {
                s.steer = true;
                if ready {
                    s.terminal = A
                }
            });
            if !ready {
                until(&mut m, Phase::Waiting).await;
                tx.send_modify(|s| s.terminal = A);
            }
        });
        assert!(h.follow && h.closed.is_empty());
        if ready {
            assert_eq!(r, report(3, 2, Exit::Complete));
            assert_eq!(h.deliveries, [Steering]);
            assert_eq!(
                *h.sent.lock().unwrap(),
                ["task", "task a a:live", "task a a:live wait wait:done edit"]
            );
        } else {
            assert_eq!(r, report(4, 2, Exit::Complete));
            assert_eq!(h.deliveries, [Steering, Mailbox]);
            assert_eq!(
                *h.sent.lock().unwrap(),
                [
                    "task",
                    "task a a:live",
                    "task a a:live wait wait:live edit",
                    "task a a:live wait wait:live edit draft mailA"
                ]
            );
        }
    }
}

#[tokio::test]
async fn immediate_terminal_is_the_original_result_only() {
    let (mut h, tx, c) = setup(&["a", "text"]);
    tx.send_modify(|s| s.terminal = A);
    let r = bounded(run(&mut h, cap(2), c)).await;
    assert_eq!(r, report(2, 1, Exit::Complete));
    assert_eq!(*h.sent.lock().unwrap(), ["task", "task a a:done"]);
    assert!(h.deliveries.is_empty() && h.closed.is_empty());
    assert_eq!(h.waits, 0);
}

#[tokio::test]
async fn after_reply_rechecks_early_terminal_and_prioritizes_mail_before_steering() {
    for observed in [false, true] {
        let (mut h, tx, c) = setup(&["text"]);
        // 宿主已核实同回合的一条运行凭据和完整回复，保留可见摘要。
        h.context
            .messages
            .push(Message::AssistantText("draft".into()));
        h.owed = A;
        h.cleanup = A;
        tx.send_modify(|s| {
            s.terminal = A;
            s.steer = true
        });
        let r = if observed {
            let (driver, mut m) = observe(&mut h, cap(1), c, EntryPoint::AfterReply);
            let r = bounded(driver).await;
            let mut steps = vec![];
            while let Some(p) = m.next().await {
                if !matches!(p.phase, Phase::Preview) {
                    steps.push(p.phase);
                }
            }
            use Phase::*;
            assert_eq!(
                steps,
                [
                    Ready,
                    Started,
                    Waiting,
                    InputCommitted(Mailbox),
                    InputCommitted(Steering),
                    Preparing,
                    Sampling,
                    ReplyCommitted(Stop::Complete),
                    Finished(Exit::Complete)
                ]
            );
            r
        } else {
            bounded(continue_after_reply(&mut h, cap(1), c)).await
        };
        assert_eq!(r, report(1, 0, Exit::Complete));
        assert_eq!(h.deliveries, [Mailbox, Steering]);
        assert_eq!(*h.sent.lock().unwrap(), ["task draft mailA edit"]);
        assert_eq!(h.waits, 1);
        assert!(h.follow && h.closed.is_empty());
    }
}

#[tokio::test]
async fn cancellation_and_terminal_do_not_race_the_cleanup_or_inject_a_late_result() {
    let (mut h, tx, c) = setup(&["a", "text"]);
    tx.send_modify(|s| s.pause_cleanup = true);
    let (driver, mut m) = observe(&mut h, cap(4), c.clone(), EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::Waiting).await;
        tx.send_modify(|s| {
            s.terminal = A;
            s.steer = true
        });
        c.cancel();
        until(&mut m, Phase::Settling).await;
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase, Phase::Settling);
        tx.send_modify(|s| s.pause_cleanup = false);
    });
    assert_eq!(r, report(2, 1, Exit::Failed(Failure::Cancelled)));
    assert_eq!(m.snapshot().phase, Phase::Finished(r.exit.clone()));
    assert_eq!(h.closed, [(r, A)]);
    assert_eq!(h.stopped, A);
    assert!(h.deliveries.is_empty() && h.follow);
    assert_eq!(h.sent.lock().unwrap().len(), 2);
    tx.send_modify(|s| {
        s.steer = false;
        s.terminal = A
    });
    h.follow = false;
    let second = bounded(continue_after_reply(&mut h, cap(1), Cancellation::new())).await;
    assert_eq!(second, report(0, 0, Exit::Complete));
    assert_eq!(line(&h.context.messages), "task a a:live draft");
    assert_eq!(h.closed.len(), 1);
}

#[tokio::test]
async fn cancel_alone_wakes_wait_and_explicit_wait_commits_before_aborting() {
    for next in ["wait", "text"] {
        let (mut h, _tx, c) = setup(&["a", next]);
        let (driver, mut m) = observe(&mut h, cap(4), c.clone(), EntryPoint::Run);
        let (r, ()) = tokio::join!(biased; bounded(driver), async {
            if next == "wait" {
                until(&mut m, Phase::ToolDispatched).await;
                until(&mut m, Phase::ToolDispatched).await;
            } else {
                until(&mut m, Phase::Waiting).await
            }
            c.cancel();
        });
        assert_eq!(
            r,
            report(
                2,
                if next == "wait" { 2 } else { 1 },
                Exit::Failed(Failure::Cancelled)
            )
        );
        assert_eq!(h.closed, [(r, A)]);
        assert!(h.follow && h.deliveries.is_empty());
        assert_eq!(
            line(&h.context.messages),
            if next == "wait" {
                "task a a:live wait wait:live"
            } else {
                "task a a:live draft"
            }
        );
    }
}

#[tokio::test]
async fn no_follow_up_or_resampling_when_wake_fails_or_has_no_input() {
    for (fault, why) in [
        (Fault::EmptyWake, Failure::Unresolved),
        (Fault::WaitFailed, Failure::Storage),
        (Fault::MailFailed, Failure::Storage),
        (Fault::CancelAtWake, Failure::Cancelled),
    ] {
        let (mut h, tx, c) = setup(&["text"]);
        h.context
            .messages
            .push(Message::AssistantText("draft".into()));
        h.owed = A;
        h.cleanup = A;
        if fault == Fault::MailFailed || fault == Fault::CancelAtWake {
            tx.send_modify(|s| s.terminal = A)
        }
        h.fault = fault;
        let r = bounded(continue_after_reply(&mut h, cap(1), c)).await;
        assert_eq!(r, report(0, 0, Exit::Failed(why)));
        assert_eq!(h.closed, [(r, A)]);
        assert!(!h.probes.contains(&FollowUp));
        assert_eq!(h.waits, 1);
        assert_eq!(line(&h.context.messages), "task draft");
        assert!(h.sent.lock().unwrap().is_empty());
    }
}

#[tokio::test]
async fn every_exit_with_outstanding_work_settles_once_without_consuming_follow_up() {
    for (steps, budget, tools, exit) in [
        (&["a"][..], 1, 1, Exit::Budget),
        (&["a", "text"], 2, 1, Exit::Budget),
        (&["a+stop"], 2, 2, Exit::Stopped),
        (&["a+bad"], 2, 2, Exit::Failed(Failure::Policy)),
        (&["a", "cut"], 2, 1, Exit::Truncated),
        (
            &["a", "failed"],
            2,
            1,
            Exit::Failed(Failure::Model(CallError::OutcomeUnknown)),
        ),
        (&["a", "a"], 2, 1, Exit::Failed(Failure::Duplicate)),
    ] {
        let (mut h, _tx, c) = setup(steps);
        let r = bounded(run(&mut h, cap(budget), c)).await;
        assert_eq!(r, report(steps.len() as u16, tools, exit));
        assert_eq!(h.closed, [(r, A)]);
        assert_eq!(h.stopped, A);
        assert_eq!(h.waits, 0);
        assert_eq!(h.sent.lock().unwrap().len(), steps.len());
        assert_eq!(
            h.probes,
            if steps.len() == 1 {
                vec![Mailbox]
            } else {
                vec![Mailbox, Mailbox, Steering]
            }
        );
    }
}

#[tokio::test]
async fn zero_turns_and_cancellation_during_commit_leave_no_cleanup_gap() {
    let (mut h, _tx, c) = setup(&[]);
    h.owed = A;
    h.cleanup = A;
    c.cancel();
    let r = bounded(continue_after_reply(&mut h, cap(0), c)).await;
    assert_eq!(r, report(0, 0, Exit::Budget));
    assert_eq!(h.closed, [(r, A)]);
    assert!(h.probes.is_empty());
    for turns in [2, 3] {
        let (mut h, _tx, c) = setup(&["a", "text"]);
        h.fault = Fault::CancelAtReply;
        let r = bounded(run(&mut h, cap(turns), c)).await;
        assert_eq!(r, report(2, 1, Exit::Failed(Failure::Cancelled)));
        assert_eq!(h.closed, [(r, A)]);
        assert_eq!(line(&h.context.messages), "task a a:live draft");
        assert_eq!(h.waits, 0);
    }
}

#[tokio::test]
async fn uncertain_cleanup_wins_and_keeps_the_original_cause_and_owner() {
    let (mut h, _tx, c) = setup(&["a+bad"]);
    h.fault = Fault::Lost;
    let (driver, m) = observe(&mut h, cap(2), c, EntryPoint::Run);
    let r = bounded(driver).await;
    assert_eq!(r, report(1, 2, Exit::Failed(Failure::Unresolved)));
    assert_eq!(m.snapshot().phase, Phase::Finished(r.exit));
    assert_eq!(h.closed, [(report(1, 2, Exit::Failed(Failure::Policy)), A)]);
    assert_eq!((h.owed, h.stopped), (A, 0));
}

#[tokio::test]
async fn a_second_command_still_blocks_follow_up_after_one_delivery() {
    let (mut h, tx, c) = setup(&["a+b", "text", "text", "text"]);
    let (driver, mut m) = observe(&mut h, cap(4), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::Waiting).await;
        tx.send_modify(|s| s.terminal = A);
        until(&mut m, Phase::InputCommitted(Mailbox)).await;
        until(&mut m, Phase::Waiting).await;
        tx.send_modify(|s| s.terminal = A | B);
    });
    assert_eq!(r, report(4, 2, Exit::Complete));
    assert_eq!(h.deliveries, [Mailbox, Mailbox]);
    assert_eq!(h.waits, 2);
    assert!(h.follow && !h.probes.contains(&FollowUp));
    assert_eq!(
        *h.sent.lock().unwrap(),
        [
            "task",
            "task a+b a:live b:live",
            "task a+b a:live b:live draft mailA",
            "task a+b a:live b:live draft mailA draft mailB"
        ]
    );
}

#[tokio::test]
async fn abandoned_wait_never_claims_settlement() {
    let (mut h, _tx, c) = setup(&["a", "text"]);
    let (driver, mut m) = observe(&mut h, cap(3), c, EntryPoint::Run);
    let mut driver = Box::pin(driver);
    tokio::select! {
        _=until(&mut m,Phase::Waiting)=>(),
        r=&mut driver=>panic!("{r:?}"),
    }
    drop(driver);
    assert_eq!(m.snapshot().phase, Phase::Abandoned);
    assert_eq!((h.owed, h.stopped), (A, 0));
    assert!(h.closed.is_empty());
}

#[tokio::test]
async fn timed_wait_pairs_without_restarting_and_later_mail_wakes_the_turn() {
    let (mut h, tx, c) = setup(&["a", "wait", "text", "text"]);
    let (driver, mut m) = observe(&mut h, cap(4), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::ToolDispatched).await;
        until(&mut m, Phase::ToolDispatched).await;
        tx.send_modify(|s| s.wait_over = Some("wait"));
        until(&mut m, Phase::Waiting).await;
        tx.send_modify(|s| s.terminal = A);
    });
    assert_eq!(r, report(4, 2, Exit::Complete));
    assert_eq!(h.deliveries, [Mailbox]);
    assert_eq!(h.used, HashSet::from(["a".into(), "wait".into()]));
    assert_eq!(
        *h.sent.lock().unwrap(),
        [
            "task",
            "task a a:live",
            "task a a:live wait wait:live",
            "task a a:live wait wait:live draft mailA"
        ]
    );
}

#[tokio::test]
async fn failed_claim_is_not_acknowledged_or_replaced_by_mail() {
    let (mut h, tx, c) = setup(&["a", "wait"]);
    h.fault = Fault::ToolFailed;
    let (driver, mut m) = observe(&mut h, cap(3), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::ToolDispatched).await;
        until(&mut m, Phase::ToolDispatched).await;
        tx.send_modify(|s| s.terminal = A);
    });
    assert_eq!(r, report(2, 2, Exit::Failed(Failure::Storage)));
    assert_eq!(h.closed, [(r, A)]);
    assert_eq!(line(&h.context.messages), "task a a:live wait");
    assert!(h.deliveries.is_empty());
    assert_eq!(h.probes, [Mailbox, Mailbox, Steering]);
}

#[tokio::test]
async fn cancelling_settlement_cannot_drop_cleanup_or_replace_a_confirmed_failure() {
    let (mut h, tx, c) = setup(&["a+bad"]);
    tx.send_modify(|s| s.pause_cleanup = true);
    let (driver, mut m) = observe(&mut h, cap(2), c.clone(), EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver), async {
        until(&mut m, Phase::Settling).await;
        c.cancel();
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase, Phase::Settling);
        tx.send_modify(|s| s.pause_cleanup = false);
    });
    assert_eq!(r, report(1, 2, Exit::Failed(Failure::Policy)));
    assert_eq!(h.closed, [(r, A)]);
    assert_eq!(h.stopped, A);
}

#[tokio::test]
async fn consumed_steering_must_not_end_another_wait() {
    let (mut h, tx, c) = setup(&["a", "wait", "text"]);
    tx.send_modify(|s| s.steer = true);
    let sent = h.sent.clone();
    let (driver, mut m) = observe(&mut h, cap(3), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver),async{
        until(&mut m,Phase::InputCommitted(Steering)).await;
        until(&mut m,Phase::ToolDispatched).await;
        tx.send_modify(|s|s.progress=9);
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase,Phase::ToolDispatched);
        assert_eq!(sent.lock().unwrap().len(),2);
        tx.send_modify(|s|s.terminal=A);
    });
    assert_eq!(r, report(3, 2, Exit::Complete));
    assert_eq!(h.deliveries, [Steering]);
    assert_eq!(
        *h.sent.lock().unwrap(),
        [
            "task",
            "task a a:live edit",
            "task a a:live edit wait wait:done"
        ]
    );
}

#[tokio::test]
async fn lost_terminal_does_not_need_another_input_to_enter_settlement() {
    for via_mail in [false, true] {
        for recovered in [false, true] {
            let (mut h, tx, c) = setup(&["a", "text", "text"]);
            tx.send_modify(|s| {
                s.pause_cleanup = true;
                if !via_mail {
                    s.terminal = A;
                    s.lost = A;
                }
            });
            let (driver, mut m) = observe(&mut h, cap(5), c, EntryPoint::Run);
            let (r, ()) = tokio::join!(biased; bounded(driver),async {
                if via_mail {
                    until(&mut m, Phase::Waiting).await;
                    tx.send_modify(|s| {s.terminal=A; s.lost=A;});
                    until(&mut m, Phase::InputCommitted(Mailbox)).await;
                }
                // 通道始终开着，只有后续在排队。不能靠补发、关闭或进度触发收尾。
                until(&mut m,Phase::Waiting).await;
                until(&mut m,Phase::Settling).await;
                let p=m.snapshot();
                assert_eq!(p.phase,Phase::Settling);
                assert_eq!((p.turns,p.tools),(if via_mail {3}else{2},1));
                tx.send_modify(|s| {s.pause_cleanup=false; if recovered {s.reclaimed=A;}});
            });
            assert_eq!(
                r,
                report(
                    if via_mail { 3 } else { 2 },
                    1,
                    Exit::Failed(Failure::Unresolved)
                )
            );
            assert_eq!(
                m.next().await.unwrap().phase,
                Phase::Finished(r.exit.clone())
            );
            assert_eq!(m.next().await, None);
            assert_eq!(h.calls, ["a"]);
            assert_eq!(h.waits, if via_mail { 2 } else { 1 });
            assert_eq!((h.owed, h.claimed, h.delivered), (0, 0, A));
            assert_eq!(h.closed, [(r, 0)]);
            assert_eq!(h.cleanup_at_exit, [A]);
            assert_eq!(
                (h.cleanup, h.stopped),
                if recovered { (0, A) } else { (A, 0) }
            );
            assert_eq!(h.pending_work().is_some(), !recovered);
            assert!(h.follow && !h.probes.contains(&FollowUp));
            if via_mail {
                assert_eq!(h.deliveries, [Mailbox]);
                assert_eq!(
                    *h.sent.lock().unwrap(),
                    ["task", "task a a:live", "task a a:live draft mailA-lost"]
                );
                assert_eq!(
                    line(&h.context.messages),
                    "task a a:live draft mailA-lost draft"
                );
            } else {
                assert!(h.deliveries.is_empty());
                assert_eq!(*h.sent.lock().unwrap(), ["task", "task a a:lost"]);
                assert_eq!(line(&h.context.messages), "task a a:lost draft");
                assert!(matches!(
                    &h.context.messages[2],
                    Message::Tool { failed: true, .. }
                ));
            }
        }
    }
}

#[tokio::test]
async fn stalled_reclamation_times_out_and_keeps_the_owner() {
    let (mut h, tx, c) = setup(&["a", "text"]);
    tx.send_modify(|s| {
        s.terminal = A;
        s.lost = A;
        s.pause_cleanup = true
    });
    let (driver, mut m) = observe(&mut h, cap(4), c, EntryPoint::Run);
    let r = tokio::time::timeout(Duration::from_secs(5), driver)
        .await
        .expect("cleanup never bounded");
    assert_eq!(r, report(2, 1, Exit::Failed(Failure::Unresolved)));
    assert_eq!(h.closed, [(r, 0)]);
    assert_eq!((h.cleanup, h.delivered, h.claimed, h.stopped), (A, A, 0, 0));
    assert_eq!(h.cleanup_at_exit, [A]);
    assert_eq!(h.sent.lock().unwrap().len(), 2);
    assert!(h.follow && !h.probes.contains(&FollowUp));
    until(&mut m, Phase::Waiting).await;
    assert_eq!(m.next().await.unwrap().phase, Phase::Settling);
    assert_eq!(
        m.next().await.unwrap().phase,
        Phase::Finished(Exit::Failed(Failure::Unresolved))
    );
}

#[tokio::test]
async fn receipt_failure_and_cancellation_skip_the_unstarted_batch_suffix() {
    for (fault, why) in [
        (Fault::ReceiptFailed, Failure::Storage),
        (Fault::CancelFirst, Failure::Cancelled),
    ] {
        let (mut h, _tx, c) = setup(&["a+b"]);
        h.fault = fault;
        let r = bounded(run(&mut h, cap(2), c)).await;
        assert_eq!(r, report(1, 1, Exit::Failed(why)));
        assert_eq!(h.closed, [(r, A)]);
        assert_eq!(h.cleanup_at_exit, [A]);
        assert_eq!(h.stopped, A);
        assert_eq!(h.calls, ["a"]);
        assert_eq!(h.probes, [Mailbox]);
        assert_eq!(h.used, HashSet::from(["a".into(), "b".into()]));
        assert_eq!(*h.sent.lock().unwrap(), ["task"]);
        assert_eq!(
            line(&h.context.messages),
            if h.fault == Fault::ReceiptFailed {
                "task a+b"
            } else {
                "task a+b a:live"
            }
        );
        assert_eq!((h.claimed, h.delivered), (0, 0));
    }
}

#[tokio::test]
async fn repeated_wait_ignores_prior_deadline_consumed_steer_and_other_terminal() {
    let (mut h, tx, c) = setup(&["a+b", "wait_b", "wait", "again", "text"]);
    let sent = h.sent.clone();
    let (driver, mut m) = observe(&mut h, cap(5), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver),async{
        for _ in 0..3 {until(&mut m,Phase::ToolDispatched).await;}
        tx.send_modify(|s|s.steer=true);
        until(&mut m,Phase::InputCommitted(Steering)).await;
        until(&mut m,Phase::ToolDispatched).await;
        tx.send_modify(|s|s.progress=1);
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase,Phase::ToolDispatched);
        assert_eq!(sent.lock().unwrap().len(),3);
        tx.send_modify(|s|s.wait_over=Some("wait"));
        until(&mut m,Phase::ToolDispatched).await;
        tx.send_modify(|s|s.terminal=B);
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase,Phase::ToolDispatched);
        assert_eq!(sent.lock().unwrap().len(),4);
        tx.send_modify(|s|s.terminal=A|B);
    });
    assert_eq!(r, report(5, 5, Exit::Complete));
    assert_eq!(h.calls, ["a", "b", "wait_b", "wait", "again"]);
    assert_eq!(h.deliveries, [Steering, Mailbox]);
    assert_eq!(
        (h.owed, h.claimed, h.cleanup, h.delivered),
        (0, 0, 0, A | B)
    );
    assert_eq!(
        *h.sent.lock().unwrap(),
        [
            "task",
            "task a+b a:live b:live",
            "task a+b a:live b:live wait_b wait_b:live edit",
            "task a+b a:live b:live wait_b wait_b:live edit wait wait:live",
            "task a+b a:live b:live wait_b wait_b:live edit wait wait:live again again:done mailB",
        ]
    );
    assert!(h.closed.is_empty() && h.follow);
}

#[tokio::test]
async fn explicit_wait_b_ignores_unrelated_a_then_delivers_a_by_mail() {
    let (mut h, tx, c) = setup(&["a+b", "wait_b", "text"]);
    let sent = h.sent.clone();
    let (driver, mut m) = observe(&mut h, cap(3), c, EntryPoint::Run);
    let (r, ()) = tokio::join!(biased; bounded(driver),async{
        for _ in 0..3 {until(&mut m,Phase::ToolDispatched).await;}
        tx.send_modify(|s|s.terminal=A);
        tokio::task::yield_now().await;
        assert_eq!(m.snapshot().phase,Phase::ToolDispatched);
        assert_eq!(sent.lock().unwrap().len(),2);
        tx.send_modify(|s|s.terminal=A|B);
    });
    assert_eq!(r, report(3, 3, Exit::Complete));
    assert_eq!(h.calls, ["a", "b", "wait_b"]);
    assert_eq!(h.deliveries, [Mailbox]);
    assert_eq!(
        (h.owed, h.claimed, h.cleanup, h.delivered),
        (0, 0, 0, A | B)
    );
    assert_eq!(
        *h.sent.lock().unwrap(),
        [
            "task",
            "task a+b a:live b:live",
            "task a+b a:live b:live wait_b wait_b:done mailA"
        ]
    );
}

#[tokio::test]
async fn explicit_wait_lost_settles_both_commands_without_a_second_delivery() {
    for reclaimed in [false, true] {
        let (mut h, tx, c) = setup(&["a+b", "wait_b", "text"]);
        tx.send_modify(|s| s.pause_cleanup = true);
        let (driver, mut m) = observe(&mut h, cap(5), c, EntryPoint::Run);
        let (r, ()) = tokio::join!(biased; bounded(driver),async{
            for _ in 0..3 {until(&mut m,Phase::ToolDispatched).await;}
            // B 的失联由显式等待交付。A 在模型拟结束时仍在运行。
            tx.send_modify(|s|{s.terminal=B;s.lost=B;});
            until(&mut m,Phase::Waiting).await;
            let transition=m.next().await.unwrap();
            assert_eq!(transition.phase,Phase::Settling);
            assert_eq!((transition.turns,transition.tools),(3,3));
            assert_eq!(m.snapshot(),transition);
            tx.send_modify(|s|{s.pause_cleanup=false;if reclaimed{s.reclaimed=B;}});
        });
        assert_eq!(r, report(3, 3, Exit::Failed(Failure::Unresolved)));
        assert_eq!(
            m.next().await.unwrap().phase,
            Phase::Finished(r.exit.clone())
        );
        assert_eq!(m.next().await, None);
        assert_eq!(h.closed, [(r, A)]);
        assert_eq!(h.cleanup_at_exit, [A | B]);
        assert_eq!(
            (h.cleanup, h.stopped),
            if reclaimed { (0, A | B) } else { (B, A) }
        );
        assert_eq!(h.pending_work().is_some(), !reclaimed);
        assert_eq!((h.owed, h.claimed, h.delivered), (0, 0, B));
        assert_eq!(h.calls, ["a", "b", "wait_b"]);
        assert_eq!(h.waits, 1);
        assert!(h.follow && h.deliveries.is_empty());
        assert_eq!(h.probes, [Mailbox, Mailbox, Steering, Mailbox, Steering]);
        assert_eq!(
            *h.sent.lock().unwrap(),
            [
                "task",
                "task a+b a:live b:live",
                "task a+b a:live b:live wait_b wait_b:lost"
            ]
        );
        assert!(
            matches!(&h.context.messages[5],Message::Tool{id,content,failed:true} if id=="wait_b" && content=="lost")
        );
        assert_eq!(
            line(&h.context.messages),
            "task a+b a:live b:live wait_b wait_b:lost draft"
        );
    }
}
