//! 单命令、单写者。静态通知、纠正和后续各一项，无真实工具或持久化。
use InputKind::{FollowUp as F, Mailbox as M, Steering as S};
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{oneshot, watch};

fn quota(turns: u16) -> Limits {
    Limits { turns, tools: 1 }
}
fn report(turns: u16, tools: u16, exit: Exit) -> Report {
    Report { turns, tools, exit }
}
fn prompt(role: &str, items: &[&str]) -> Value {
    json!([role, [role], items])
}
fn calls(host: &Desk) -> Vec<Value> {
    host.sent.lock().unwrap().clone()
}
fn trace(host: &Desk) -> Vec<InputKind> {
    host.checked.iter().map(|x| x.0).collect()
}

#[tokio::test]
async fn denial_and_empty_sources() {
    let (mut h, mut c) = desk("review");
    let (r, ()) = bounded(async {
        tokio::join!(run(&mut h, quota(4), Cancellation::new()), async {
            assert_eq!((&mut c.asked).await.unwrap(), "review");
            c.approve(false);
        })
    })
    .await;
    assert_eq!(r, report(2, 1, Exit::Complete));
    assert_eq!(h.starts, 0);
    assert_eq!(
        h.checked,
        vec![
            (M, Ok(false)),
            (M, Ok(false)),
            (S, Ok(false)),
            (M, Ok(false)),
            (S, Ok(false)),
            (F, Ok(false))
        ]
    );
    assert_eq!(
        calls(&h),
        [
            prompt("review", &["review"]),
            prompt("review", &["review", "lookup", "refused"])
        ]
    );
    assert!(matches!(
        &h.history.messages[2],
        Message::Tool { failed: true, .. }
    ));
    h.checked.clear();
    for (turns, exit) in [(0, Exit::Budget), (2, Exit::Complete)] {
        assert_eq!(
            continue_after_reply(&mut h, Limits { turns, tools: 0 }, Cancellation::new()).await,
            report(0, 0, exit)
        );
        if turns == 0 {
            assert!(h.checked.is_empty())
        }
    }
    assert_eq!(trace(&h), [M, S, F]);
    assert_eq!(calls(&h).len(), 2);
}

#[tokio::test]
async fn ready_after_receipt() {
    let (mut h, mut c) = desk("edit");
    // 执行者写完运行凭据后，终态和用户输入在返还控制权前同时就绪。
    h.on_receipt = Some(c.feed.clone());
    let (r, ()) = bounded(async {
        tokio::join!(run(&mut h, quota(4), Cancellation::new()), async {
            assert_eq!((&mut c.asked).await.unwrap(), "edit");
            c.approve(true);
        })
    })
    .await;
    assert_eq!(r, report(3, 1, Exit::Complete));
    assert_eq!(trace(&h), [M, M, S, M, S, F, M, S, F]);
    assert_eq!(h.receipts, [M, S, F]);
    assert_eq!((h.pending, h.starts, h.proposed.as_ref()), (false, 1, None));
    assert_eq!(
        calls(&h),
        [
            prompt("edit", &["edit"]),
            prompt(
                "edit",
                &["edit", "lookup", "running", "edit:done", "edit:note"]
            ),
            prompt(
                "edit",
                &[
                    "edit",
                    "lookup",
                    "running",
                    "edit:done",
                    "edit:note",
                    "answer",
                    "edit:next"
                ]
            ),
        ]
    );
}

#[tokio::test]
async fn simultaneous_delivery() {
    let (mut h, c) = desk("edit");
    let (driver, mut observer) = observe(&mut h, quota(5), Cancellation::new(), EntryPoint::Run);
    let (r, ()) = bounded(async { tokio::join!(driver, c.finish_after_wait("edit")) }).await;
    assert_eq!(r, report(4, 1, Exit::Complete));
    assert_eq!(trace(&h), [M, M, S, M, S, M, S, F, M, S, F]);
    assert_eq!(h.receipts, [M, S, F]);
    assert_eq!((h.starts, h.pending, h.proposed.as_ref()), (1, false, None));
    let mut phases = vec![];
    while let Some(p) = observer.next().await {
        if let Phase::InputCommitted(k) = p.phase {
            phases.push(k)
        }
    }
    assert_eq!(phases, h.receipts);
    check_delivery(&h, "edit");
}

fn check_delivery(h: &Desk, role: &str) {
    let done = format!("{role}:done");
    let note = format!("{role}:note");
    let next = format!("{role}:next");
    let mut items = vec![role, "lookup", "running"];
    let mut expected = vec![prompt(role, &[role]), prompt(role, &items)];
    items.extend(["answer", &done, &note]);
    expected.push(prompt(role, &items));
    items.extend(["answer", &next]);
    expected.push(prompt(role, &items));
    assert_eq!(calls(h), expected);
}

#[tokio::test]
async fn mailbox_write_failed() {
    let (mut h, c) = desk("review");
    h.fail = Some(M);

    let (r, ()) = bounded(async {
        tokio::join!(
            run(&mut h, quota(5), Cancellation::new()),
            c.finish_after_wait("review")
        )
    })
    .await;
    assert_eq!(r, report(2, 1, Exit::Failed(Failure::Unresolved)));
    assert_eq!(
        h.proposed,
        Some(report(2, 1, Exit::Failed(Failure::Storage)))
    );
    assert_eq!(trace(&h), [M, M, S, M]);
    assert_eq!(h.checked.last(), Some(&(M, Err(Failure::Storage))));
    assert!(h.receipts.is_empty() && h.pending && h.closed && *h.feed.borrow() == Ready::All);
    assert!(matches!(h.history.messages.last(),Some(Message::Assistant(a)) if a.text=="answer"));
    assert_eq!((h.starts, calls(&h).len()), (1, 2));
}

#[tokio::test]
async fn steering_write_failed() {
    let (mut h, c) = desk("edit");
    h.fail = Some(S);

    let (r, ()) = bounded(async {
        tokio::join!(
            run(&mut h, quota(5), Cancellation::new()),
            c.finish_after_wait("edit")
        )
    })
    .await;
    assert_eq!(r, report(2, 1, Exit::Failed(Failure::Storage)));
    assert_eq!(trace(&h), [M, M, S, M, S]);
    assert_eq!(h.checked.last(), Some(&(S, Err(Failure::Storage))));
    assert_eq!(h.receipts, [M]);
    assert!(matches!(h.history.messages.last(),Some(Message::User(t)) if t=="edit:done"));
    assert_eq!((h.pending, h.starts, calls(&h).len()), (false, 1, 2));
    assert!(*h.feed.borrow() == Ready::All);
    assert!(matches!(h.history.messages.as_slice(), [
        Message::User(start),Message::Assistant(a),Message::Tool{id,content,failed:false},
        Message::Assistant(reply),Message::User(done)
    ] if start=="edit" && a.calls.len()==1 && &a.calls[0].id==id && id=="lookup"
       && content=="running" && reply.stop==Stop::Complete && done=="edit:done"));
    h.fail = None;
    let r = run(&mut h, Limits { turns: 3, tools: 0 }, Cancellation::new()).await;
    assert_eq!(r, report(3, 0, Exit::Complete));
    assert_eq!(h.receipts, [M, S, F]);
    assert_eq!(h.starts, 1);
    assert_eq!(
        &calls(&h)[2..],
        [
            prompt(
                "edit",
                &["edit", "lookup", "running", "answer", "edit:done"]
            ),
            prompt(
                "edit",
                &[
                    "edit",
                    "lookup",
                    "running",
                    "answer",
                    "edit:done",
                    "answer",
                    "edit:note"
                ]
            ),
            prompt(
                "edit",
                &[
                    "edit",
                    "lookup",
                    "running",
                    "answer",
                    "edit:done",
                    "answer",
                    "edit:note",
                    "answer",
                    "edit:next"
                ]
            ),
        ]
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum StopAt {
    Approval,
    Waiting,
    Lost,
}
#[tokio::test]
async fn stop_one_role() {
    for at in [StopAt::Approval, StopAt::Waiting, StopAt::Lost] {
        bounded(pair(at)).await
    }
}
async fn pair(at: StopAt) {
    let (mut left, mut a) = desk("edit");
    let (mut right, mut b) = desk("review");
    left.lost = at == StopAt::Lost;
    let late = a.feed.clone();
    let stop = Cancellation::new();
    let keep = Cancellation::new();
    let (da, mut view) = observe(&mut left, quota(5), stop.clone(), EntryPoint::Run);
    let (x, y, ()) = tokio::join!(da, run(&mut right, quota(5), keep.clone()), async {
        assert_eq!((&mut a.asked).await.unwrap(), "edit");
        assert_eq!((&mut b.asked).await.unwrap(), "review");
        if at != StopAt::Approval {
            a.approve(true);
            a.waiting.await.unwrap();
        }
        stop.cancel();
        while view.next().await.is_some() {}
        assert!(!keep.is_cancelled());
        b.approve(true);
        b.waiting.await.unwrap();
        b.feed.send(Ready::All).unwrap();
    });
    assert_eq!(y, report(4, 1, Exit::Complete));
    assert_eq!(
        (right.starts, right.pending, right.proposed.as_ref()),
        (1, false, None)
    );
    assert_eq!(right.receipts, [M, S, F]);
    check_delivery(&right, "review");
    assert!(left.receipts.is_empty());
    let cancelled = Exit::Failed(Failure::Cancelled);
    if at == StopAt::Approval {
        assert_eq!(x, report(1, 1, cancelled));
        assert_eq!(calls(&left), [prompt("edit", &["edit"])]);
        assert_eq!(
            (left.starts, left.pending, left.proposed.as_ref()),
            (0, false, None)
        );
        assert!(
            matches!(left.history.messages.last(),Some(Message::Assistant(r)) if r.calls.len()==1)
        );
    } else {
        assert_eq!(left.proposed, Some(report(2, 1, cancelled.clone())));
        // 已经退出。旧执行方虽可送达信号，旧邮箱不得再向会话写入。
        let saved = left.history.messages.clone();
        late.send(Ready::All).unwrap();
        assert_eq!(
            left.accept_input(M, &Cancellation::new()).await,
            Err(Failure::Unresolved)
        );
        assert_eq!(left.history.messages, saved);
        assert!(left.receipts.is_empty());
        assert_eq!(
            (left.starts, left.closed, left.pending),
            (1, true, at == StopAt::Lost)
        );
        assert_eq!(
            calls(&left),
            [
                prompt("edit", &["edit"]),
                prompt("edit", &["edit", "lookup", "running"])
            ]
        );
        assert_eq!(
            x,
            report(
                2,
                1,
                if left.lost {
                    Exit::Failed(Failure::Unresolved)
                } else {
                    cancelled
                }
            )
        );
    }
}
async fn bounded<T>(f: impl Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), f)
        .await
        .unwrap()
}

struct Console {
    asked: oneshot::Receiver<&'static str>,
    vote: Option<oneshot::Sender<bool>>,
    waiting: oneshot::Receiver<()>,
    feed: watch::Sender<Ready>,
}
impl Console {
    async fn finish_after_wait(mut self, role: &str) {
        assert_eq!((&mut self.asked).await.unwrap(), role);
        self.approve(true);
        self.waiting.await.unwrap();
        self.feed.send(Ready::All).unwrap();
    }
    fn approve(&mut self, grant: bool) {
        self.vote.take().unwrap().send(grant).unwrap()
    }
}
type Log = Arc<Mutex<Vec<Value>>>;
struct Desk {
    role: &'static str,
    history: Context,
    sent: Log,
    asked: Option<oneshot::Sender<&'static str>>,
    vote: oneshot::Receiver<bool>,
    waiting: Option<oneshot::Sender<()>>,
    feed: watch::Receiver<Ready>,
    on_receipt: Option<watch::Sender<Ready>>,
    checked: Vec<(InputKind, Result<bool, Failure>)>,
    receipts: Vec<InputKind>,
    starts: u8,
    pending: bool,
    closed: bool,
    lost: bool,
    proposed: Option<Report>,
    fail: Option<InputKind>,
}
fn desk(role: &'static str) -> (Desk, Console) {
    let (mut history, (ask, asked), (vote, choice), (wake, waiting), (feed, inbox)) = (
        Context::user(role),
        oneshot::channel(),
        oneshot::channel(),
        oneshot::channel(),
        watch::channel(Ready::Empty),
    );
    history.system = Some(role.into());
    history.tools.push(Tool {
        name: role.into(),
        description: "lookup".into(),
        parameters: json!({"type":"object","additionalProperties":false}),
    });
    (
        Desk {
            role,
            history,
            sent: Log::default(),
            asked: Some(ask),
            vote: choice,
            waiting: Some(wake),
            feed: inbox,
            on_receipt: None,
            checked: vec![],
            receipts: vec![],
            starts: 0,
            pending: false,
            closed: false,
            lost: false,
            proposed: None,
            fail: None,
        },
        Console {
            asked,
            vote: Some(vote),
            waiting,
            feed,
        },
    )
}
impl Desk {
    async fn approval(&mut self, call: &ToolCall, cancel: &Cancellation) -> Result<bool, Failure> {
        if self.closed
            || call.id != "lookup"
            || call.name != self.role
            || !matches!(self.history.messages.last(),Some(Message::Assistant(r)) if r.calls.as_slice()==std::slice::from_ref(call))
        {
            return Err(Failure::Policy);
        }
        self.asked
            .take()
            .ok_or(Failure::Duplicate)?
            .send(self.role)
            .map_err(|_| Failure::Policy)?;
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(Failure::Cancelled),
            v = &mut self.vote => v.map_err(|_| Failure::Policy),
        }
    }

    fn source(&self, k: InputKind) -> Result<&'static str, Failure> {
        match k {
            k if self.fail == Some(k) => Err(Failure::Storage),
            M if self.pending => Ok("done"),
            S => Ok("note"),
            F => Ok("next"),
            _ => Err(Failure::Policy),
        }
    }

    fn commit_source(&mut self, k: InputKind) -> Result<bool, Failure> {
        if self.closed {
            return Err(Failure::Unresolved);
        }
        if !self.feed.borrow().contains(k) || self.receipts.contains(&k) {
            return Ok(false);
        }
        let suffix = self.source(k)?;
        self.history
            .messages
            .push(Message::User(format!("{}:{suffix}", self.role)));
        self.receipts.push(k);
        if k == M {
            self.pending = false;
        }
        Ok(true)
    }
}
#[async_trait::async_trait]
impl Host for Desk {
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        if self.pending { Some(self) } else { None }
    }
    async fn accept_input(&mut self, k: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        let result = self.commit_source(k);
        self.checked.push((k, result.clone()));
        result
    }
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .map_err(|_| Failure::Policy)?
            .resolve("deepseek:deepseek-v4-pro")
            .map_err(|_| Failure::Policy)?
            .clone();
        Ok(Sample {
            model,
            context: self.history.clone(),
            options: CallOptions::with_adapter(Local(self.sent.clone())),
        })
    }
    async fn commit(&mut self, r: &Reply) -> Result<(), Failure> {
        if !r.calls.is_empty() && (r.calls.len() != 1 || self.asked.is_none()) {
            return Err(Failure::Duplicate);
        }
        self.history.messages.push(r.clone().into());
        Ok(())
    }
    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        let grant = self.approval(call, cancel).await?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        if grant {
            self.starts += 1;
            self.pending = true
        }
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: if grant { "running" } else { "refused" }.into(),
            failed: !grant,
        });
        if grant && let Some(sender) = self.on_receipt.take() {
            sender.send_replace(Ready::All);
        }
        Ok(Control::Continue)
    }
}
#[async_trait::async_trait]
impl PendingWork for Desk {
    async fn wait(&mut self, cancel: &Cancellation) -> Result<(), Failure> {
        self.waiting
            .take()
            .ok_or(Failure::Unresolved)?
            .send(())
            .map_err(|_| Failure::Unresolved)?;
        tokio::select! {
            biased;
            _ = cancel.cancelled() => Err(Failure::Cancelled),
            r = self.feed.wait_for(|ready| *ready == Ready::All) => r.map(|_| ()).map_err(|_| Failure::Unresolved),
        }
    }
    async fn settle(&mut self, r: &Report, _: &Cancellation) -> Result<(), Failure> {
        self.closed = true;
        self.proposed = Some(r.clone());
        if self.lost || (*self.feed.borrow() == Ready::All && !self.receipts.contains(&M)) {
            return Err(Failure::Unresolved);
        }
        self.pending = false;
        Ok(())
    }
}
// 仅比较文本会混淆通知、助手回答和工具结果。投影前逐条核实角色和配对。
fn checked_body<'a>(message: &'a Message, role: &str) -> &'a str {
    match message {
        Message::User(s) => {
            assert!(s == role || s.starts_with(&format!("{role}:")));
            s
        }
        Message::Assistant(a) if a.stop == Stop::ToolUse => {
            assert_eq!(a.calls.len(), 1);
            let tool = &a.calls[0];
            assert_eq!(tool.name, role);
            assert_eq!(tool.arguments, json!({}));
            &tool.id
        }
        Message::Assistant(a) => {
            assert_eq!(a.stop, Stop::Complete);
            assert!(a.calls.is_empty());
            assert_eq!(a.text, "answer");
            &a.text
        }
        Message::Tool {
            id,
            content,
            failed,
        } => {
            assert_eq!(id, "lookup");
            assert_eq!(content, if *failed { "refused" } else { "running" });
            content
        }
        _ => panic!("unexpected input"),
    }
}
struct Local(Log);
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let texts: Vec<&str> = r
            .context
            .messages
            .iter()
            .map(|m| checked_body(m, r.context.system.as_deref().unwrap()))
            .collect();
        let tools: Vec<_> = r.context.tools.iter().map(|t| &t.name).collect();
        Ok(json!([r.context.system, tools, texts]))
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        self.0.lock().unwrap().push(v.clone());
        if v[2].as_array().unwrap().len() == 1 {
            out.emit(Part::ToolStart {
                index: 0,
                id: "lookup".into(),
                name: v[1][0].as_str().unwrap().into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            out.emit(Part::End(Stop::ToolUse)).await
        } else {
            out.emit(Part::Text("answer".into())).await?;
            out.emit(Part::End(Stop::Complete)).await
        }
    }
}

// 观察到后续已排队时，运行仍必须停在同一次等待中。
#[tokio::test]
async fn follow_up_alone_cannot_release_wait() {
    let (mut host, mut control) = desk("edit");
    bounded(async {
        let driver = run(&mut host, quota(5), Cancellation::new());
        tokio::pin!(driver);
        tokio::select! {
            r = &mut driver => panic!("unexpected exit {r:?}"),
            _ = async {
                assert_eq!((&mut control.asked).await.unwrap(), "edit");
                control.approve(true);
                (&mut control.waiting).await.unwrap();
            } => {}
        }
        let only_next = Ready::FollowUp;
        assert!(only_next.contains(F));
        assert!(!only_next.contains(M) && !only_next.contains(S));
        control.feed.send(only_next).unwrap();
        // 本线程优先轮询驱动一次，不用 sleep 猜测到达时刻。
        tokio::select! {
            biased;
            r = &mut driver => panic!("follow-up woke wait {r:?}"),
            _ = std::future::ready(()) => {}
        }
        control.feed.send(Ready::All).unwrap();
        assert_eq!(driver.await, report(4, 1, Exit::Complete));
    })
    .await;
    assert_eq!(trace(&host), [M, M, S, M, S, M, S, F, M, S, F]);
    assert_eq!(host.receipts, [M, S, F]);
    check_delivery(&host, "edit");
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ready {
    Empty,
    FollowUp,
    All,
}
impl Ready {
    fn contains(self, k: InputKind) -> bool {
        match self {
            Self::Empty => false,
            Self::FollowUp => k == F,
            Self::All => true,
        }
    }
}

#[tokio::test]
async fn no_mailbox_claim_without_a_terminal_result() {
    let (mut host, control) = desk("review");
    let before = host.history.messages.clone();
    let token = Cancellation::new();
    assert_eq!(host.accept_input(M, &token).await, Ok(false));

    control.feed.send(Ready::FollowUp).unwrap();
    assert_eq!(host.accept_input(M, &token).await, Ok(false));
    assert_eq!(host.accept_input(S, &token).await, Ok(false));

    // 即使来源声称已就绪，未启动核查的角色也不能认领终态。
    control.feed.send(Ready::All).unwrap();
    assert_eq!(host.accept_input(M, &token).await, Err(Failure::Policy));
    assert_eq!(host.history.messages, before);
    assert!(host.receipts.is_empty());
}
