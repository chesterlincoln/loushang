//! 仅用公开 API。每个宿主模拟一个受信会话，模型与工具都离线。
use InputKind::{FollowUp, Steering};
use async_trait::async_trait;
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    sync::{Arc, Mutex},
};
use tokio::{
    sync::Notify,
    time::{Duration, timeout},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Note {
    id: u8,
    task: u8,
    kind: InputKind,
    text: &'static str,
}
const FIRST: Note = Note {
    id: 99,
    task: 0,
    kind: Steering,
    text: "来源",
};
const SECOND: Note = Note {
    id: 20,
    text: "日期",
    ..FIRST
};
const NEXT: Note = Note {
    id: 1,
    task: 0,
    kind: FollowUp,
    text: "周报",
};

#[derive(Default)]
struct Inbox {
    active: u8,
    queue: Vec<Note>,
    receipts: Vec<Note>,
}

impl Inbox {
    fn submit(&mut self, item: Note) -> Result<bool, Failure> {
        if let Some(old) = self
            .queue
            .iter()
            .chain(&self.receipts)
            .find(|n| n.id == item.id)
        {
            return if *old == item {
                Ok(false)
            } else {
                Err(Failure::Duplicate)
            };
        }
        // 夹具只容纳一个独立后续，不接入系统邮箱。
        if self.active != item.task
            || item.id == 0
            || !matches!(item.kind, Steering | FollowUp)
            || (item.kind == FollowUp && self.queue.iter().any(|n| n.kind == FollowUp))
        {
            return Err(Failure::Policy);
        }
        self.queue.push(item);
        Ok(true)
    }
}

#[test]
fn invalid_inputs_cannot_displace_accepted_work() {
    let mut book = Inbox::default();
    assert_eq!(book.submit(NEXT), Ok(true));
    for item in [
        Note { id: 0, ..FIRST },
        Note {
            id: 3,
            kind: InputKind::Mailbox,
            ..FIRST
        },
        Note { id: 4, ..NEXT },
    ] {
        assert_eq!(book.submit(item), Err(Failure::Policy));
    }
    assert_eq!(book.queue, [NEXT]);
    assert!(book.receipts.is_empty());
}

enum Answer {
    Tool,
    Flood,
    Cut,
    Text,
}
#[derive(Default)]
struct Wire {
    sent: Vec<Value>,
    script: VecDeque<Answer>,
}

struct Offline(Arc<Mutex<Wire>>);

async fn request_tool(data: &Value, out: &Output) -> Result<(), CallError> {
    let name = data[1].as_str().unwrap().to_owned();
    out.emit(Part::ToolStart {
        index: 0,
        id: "q".into(),
        name,
    })
    .await?;
    out.emit(Part::Arguments {
        index: 0,
        fragment: "{}".into(),
    })
    .await?;
    out.emit(Part::End(Stop::ToolUse)).await
}

#[async_trait]
impl Adapter for Offline {
    fn prepare(&self, req: Request<'_>) -> Result<Value, CallError> {
        assert!(req.streaming);
        let ctx = req.context;
        assert_eq!(ctx.tools.len(), 1);
        assert_eq!(ctx.tools[0].description, "本角色唯一工具");
        assert_eq!(
            ctx.tools[0].parameters,
            json!({"type":"object","additionalProperties":false})
        );
        let messages: Vec<_> = ctx
            .messages
            .iter()
            .map(|m| match m {
                Message::User(s) => json!(["user", s]),
                Message::Assistant(r) if r.stop == Stop::Complete && r.calls.is_empty() => {
                    json!(["done", r.text])
                }
                Message::Assistant(r)
                    if r.stop == Stop::ToolUse && r.calls.len() == 1 && r.text.is_empty() =>
                {
                    let c = &r.calls[0];
                    json!(["call", c.id, c.name, c.arguments])
                }
                Message::Tool {
                    id,
                    content,
                    failed,
                } => json!(["result", id, content, failed]),
                _ => panic!("unexpected history"),
            })
            .collect();
        Ok(json!([ctx.system, ctx.tools[0].name, messages]))
    }
    async fn send(&self, data: &Value, out: &Output) -> Result<(), CallError> {
        let answer = {
            let mut wire = self.0.lock().unwrap();
            wire.sent.push(data.clone());
            wire.script.pop_front().unwrap()
        };
        match answer {
            Answer::Tool => request_tool(data, out).await,
            Answer::Cut => {
                out.emit(Part::Text("草稿".into())).await?;
                Err(CallError::Unavailable)
            }
            Answer::Flood => {
                for _ in 0..70 {
                    out.emit(Part::Text("x".into())).await?;
                }
                out.emit(Part::End(Stop::Complete)).await
            }
            Answer::Text => {
                out.emit(Part::Text("ok".into())).await?;
                out.emit(Part::End(Stop::Complete)).await
            }
        }
    }
}

#[derive(Default)]
struct Steps {
    awaiting: Notify,
    approve: Notify,
    running: Notify,
    finish: Notify,
}

enum Execution {
    Deny,
    Allow,
    UnknownResult,
    Pause(Arc<Steps>),
}

struct Desk {
    history: Context,
    input: Arc<Mutex<Inbox>>,
    wire: Arc<Mutex<Wire>>,
    calls: HashSet<String>,
    late: Option<Note>,
    blocked_switch: Option<(u8, Note)>,
    execution: Execution,
    actions: Vec<String>,
    stop_after: Option<Note>,
    storage_failure: bool,
    previews: usize,
    queues: Vec<Vec<Note>>,
}

impl Desk {
    fn new(role: &str, name: &str, answers: impl IntoIterator<Item = Answer>) -> Self {
        let mut history = Context::user(format!("{role}任务"));
        history.system = Some(role.into());
        history.tools.push(Tool {
            name: name.into(),
            description: "本角色唯一工具".into(),
            parameters: json!({"type":"object","additionalProperties":false}),
        });
        Self {
            history,
            input: Arc::default(),
            wire: Arc::new(Mutex::new(Wire {
                sent: vec![],
                script: answers.into_iter().collect(),
            })),
            calls: HashSet::new(),
            late: None,
            blocked_switch: None,
            execution: Execution::Deny,
            actions: vec![],
            stop_after: None,
            storage_failure: false,
            previews: 0,
            queues: vec![],
        }
    }
    fn sent(&self) -> Vec<Value> {
        self.wire.lock().unwrap().sent.clone()
    }
    fn check(&self, pending: &[Note], receipts: &[Note], task: u8) {
        let ledger = self.input.lock().unwrap();
        assert_eq!(ledger.queue, pending);
        assert_eq!(ledger.receipts, receipts);
        assert_eq!(ledger.active, task);
    }
}

#[async_trait]
impl Host for Desk {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.queues.push(self.input.lock().unwrap().queue.clone());
        let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
        Ok(Sample {
            model: catalog.models().next().unwrap().clone(),
            context: self.history.clone(),
            options: CallOptions {
                max_attempts: 2,
                ..CallOptions::with_adapter(Offline(self.wire.clone()))
            },
        })
    }

    fn display(&mut self, _: Event) {
        self.previews += 1;
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        if reply.calls.iter().any(|c| self.calls.contains(&c.id)) {
            return Err(Failure::Duplicate);
        }
        self.calls.extend(reply.calls.iter().map(|c| c.id.clone()));
        self.history.messages.push(reply.clone().into());
        Ok(())
    }

    async fn accept_input(
        &mut self,
        kind: InputKind,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        // 确定性注入在上一次 Steering 判空之后、认领 FollowUp 之前。
        if kind == FollowUp
            && let Some(note) = self.late.take()
        {
            assert!(self.input.lock().unwrap().submit(note)?);
        }
        let mut book = self.input.lock().unwrap();
        let Some(pos) = book.queue.iter().position(|n| n.kind == kind) else {
            return Ok(false);
        };
        let item = book.queue[pos];
        if self.storage_failure {
            return Err(Failure::Storage);
        }
        if kind == FollowUp {
            // 切换工作与复查已受理的当前补充共用同一临界区。
            if book.queue.iter().any(|n| n.kind == Steering) {
                self.blocked_switch = Some((book.active, item));
                return Err(Failure::Policy);
            }
            book.active = item.id;
        }
        self.history.messages.push(Message::User(item.text.into()));
        book.receipts.push(item);
        book.queue.remove(pos);
        if self.stop_after == Some(item) {
            cancel.cancel();
        }
        Ok(true)
    }

    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        assert!(self.calls.contains(&call.id));
        assert_eq!(call.name, self.history.tools[0].name);
        let refused = matches!(self.execution, Execution::Deny);
        if let Execution::Pause(gate) = &self.execution {
            gate.awaiting.notify_one();
            tokio::select! {
                _ = cancel.cancelled()=>return Err(Failure::Cancelled),
                _ = gate.approve.notified()=>{}
            }
        }
        if !refused {
            if cancel.is_cancelled() {
                return Err(Failure::Cancelled);
            }
            self.actions.push(call.name.clone());
            if let Execution::Pause(gate) = &self.execution {
                gate.running.notify_one();
                gate.finish.notified().await;
            }
            if matches!(self.execution, Execution::UnknownResult) {
                return Err(Failure::Unresolved);
            }
        }
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: if refused { "拒绝" } else { "完成" }.into(),
            failed: refused,
        });
        Ok(Control::Continue)
    }
}

fn limits(turns: u16, tools: u16) -> Limits {
    Limits { turns, tools }
}
fn report(turns: u16, tools: u16, exit: Exit) -> Report {
    Report { turns, tools, exit }
}

#[tokio::test]
async fn late_correction_cannot_cross_the_task_boundary() {
    let mut host = Desk::new("编辑", "edit", [Answer::Text, Answer::Text, Answer::Text]);
    // 本例控制方只准处理这两条输入，含首轮一共三轮、零工具。
    let authorized = limits(3, 0);
    assert!(host.input.lock().unwrap().submit(NEXT).unwrap());
    host.late = Some(FIRST);
    let first = run(&mut host, authorized, Cancellation::new()).await;
    assert_eq!(
        first,
        report(1, 0, Exit::Failed(Failure::Policy)),
        "observed {:?} {:?}",
        host.input.lock().unwrap().receipts,
        host.sent()
    );
    host.check(&[NEXT, FIRST], &[], 0);
    assert_eq!(host.sent().len(), 1);
    // 此受控宿主只在切换竞争时记下这次冲突。不能见到 Policy 就重试。
    assert_eq!(host.blocked_switch.take(), Some((0, NEXT)));
    assert!(
        matches!(host.history.messages.as_slice(),[Message::User(start),Message::Assistant(a)] if start=="编辑任务" && a.text=="ok" && a.stop==Stop::Complete && a.calls.is_empty())
    );
    let available = limits(
        authorized.turns - first.turns,
        authorized.tools - first.tools,
    );
    assert_eq!(available, limits(2, 0));
    let resumed = continue_after_reply(&mut host, available, Cancellation::new()).await;
    assert_eq!(resumed, report(2, 0, Exit::Complete));
    host.check(&[], &[FIRST, NEXT], 1);
    let mut inbox = host.input.lock().unwrap();
    assert_eq!(inbox.submit(FIRST), Ok(false));
    assert_eq!(
        inbox.submit(Note { task: 1, ..FIRST }),
        Err(Failure::Duplicate)
    );
    assert_eq!(inbox.submit(Note { id: 30, ..FIRST }), Err(Failure::Policy));
    drop(inbox);
    host.check(&[], &[FIRST, NEXT], 1);
    assert_eq!(
        host.sent(),
        [
            json!(["编辑", "edit", [["user", "编辑任务"]]]),
            json!([
                "编辑",
                "edit",
                [["user", "编辑任务"], ["done", "ok"], ["user", "来源"]]
            ]),
            json!([
                "编辑",
                "edit",
                [
                    ["user", "编辑任务"],
                    ["done", "ok"],
                    ["user", "来源"],
                    ["done", "ok"],
                    ["user", "周报"]
                ]
            ]),
        ]
    );
}

async fn arrivals(gate: Arc<Steps>, inbox: Arc<Mutex<Inbox>>, wire: Arc<Mutex<Wire>>) {
    gate.awaiting.notified().await;
    {
        let mut book = inbox.lock().unwrap();
        assert_eq!(book.submit(FIRST), Ok(true));
        assert_eq!(book.submit(FIRST), Ok(false));
        assert_eq!(
            book.submit(Note {
                text: "替换",
                ..FIRST
            }),
            Err(Failure::Duplicate)
        );
        assert_eq!(book.queue, [FIRST]);
        assert!(book.receipts.is_empty());
    }
    assert_eq!(wire.lock().unwrap().sent.len(), 1);
    gate.approve.notify_one();
    gate.running.notified().await;
    {
        let mut book = inbox.lock().unwrap();
        assert_eq!(book.submit(SECOND), Ok(true));
        assert_eq!(book.submit(NEXT), Ok(true));
        assert_eq!(book.queue, [FIRST, SECOND, NEXT]);
        assert!(book.receipts.is_empty());
    }
    assert_eq!(wire.lock().unwrap().sent.len(), 1);
    gate.finish.notify_one();
}

fn edit_history() -> Vec<Value> {
    let mut history = vec![json!(["user", "编辑任务"])];
    let mut result = vec![json!(["编辑", "edit", history])];
    history.extend([
        json!(["call", "q", "edit", {}]),
        json!(["result", "q", "完成", false]),
        json!(["user", "来源"]),
    ]);
    result.push(json!(["编辑", "edit", history]));
    history.extend([json!(["done", "x".repeat(70)]), json!(["user", "日期"])]);
    result.push(json!(["编辑", "edit", history]));
    history.extend([json!(["done", "ok"]), json!(["user", "周报"])]);
    result.push(json!(["编辑", "edit", history]));
    result
}

#[tokio::test]
async fn approval_running_and_trimmed_events_keep_roles_separate() {
    let gate = Arc::new(Steps::default());
    let mut editor = Desk::new(
        "编辑",
        "edit",
        [Answer::Tool, Answer::Flood, Answer::Text, Answer::Text],
    );
    editor.execution = Execution::Pause(gate.clone());
    let submit = arrivals(gate, editor.input.clone(), editor.wire.clone());
    let mut reader = Desk::new("核对", "read", [Answer::Tool, Answer::Text]);
    let check = Note {
        text: "范围",
        ..FIRST
    };
    assert_eq!(reader.input.lock().unwrap().submit(check), Ok(true));
    let (edit, mut slow) = observe(
        &mut editor,
        limits(4, 1),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let (read, disconnected) = observe(
        &mut reader,
        limits(2, 1),
        Cancellation::new(),
        EntryPoint::Run,
    );
    drop(disconnected);
    let (a, b, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(edit, read, submit)
    })
    .await
    .unwrap();
    assert_eq!(a, report(4, 1, Exit::Complete));
    assert_eq!(b, report(2, 1, Exit::Complete));
    assert_eq!(slow.snapshot().phase, Phase::Finished(Exit::Complete));
    assert_eq!((slow.snapshot().turns, slow.snapshot().tools), (4, 1));
    let mut suffix = vec![];
    while let Some(item) = slow.next().await {
        suffix.push(item);
    }
    assert_eq!(suffix.len(), 64);
    assert!(suffix[0].sequence > 0);
    assert!(
        suffix
            .windows(2)
            .all(|w| w[1].sequence == w[0].sequence + 1)
    );
    assert_eq!(suffix.last(), Some(&slow.snapshot()));
    assert!(
        !suffix
            .iter()
            .any(|p| matches!(p.phase, Phase::ToolDispatched | Phase::ToolReturned(_)))
    );
    assert_eq!(editor.actions, ["edit"]);
    assert!(reader.actions.is_empty());
    editor.check(&[], &[FIRST, SECOND, NEXT], 1);
    reader.check(&[], &[check], 0);
    assert_eq!(
        editor.queues,
        [vec![], vec![SECOND, NEXT], vec![NEXT], vec![]]
    );
    assert_eq!(reader.queues, [vec![check], vec![]]);
    assert_eq!(editor.sent(), edit_history());
    assert_eq!(
        reader.sent(),
        [
            json!(["核对", "read", [["user", "核对任务"]]]),
            json!([
                "核对",
                "read",
                [
                    ["user", "核对任务"],
                    ["call", "q", "read", {}],
                    ["result", "q", "拒绝", true],
                    ["user", "范围"]
                ]
            ])
        ]
    );
}

#[tokio::test]
async fn cancellation_cut_and_zero_budget_do_not_consume_again() {
    let mut host = Desk::new(
        "编辑",
        "edit",
        [Answer::Tool, Answer::Cut, Answer::Text, Answer::Text],
    );
    host.execution = Execution::Allow;
    host.stop_after = Some(FIRST);
    {
        let mut inbox = host.input.lock().unwrap();
        assert_eq!(inbox.submit(FIRST), Ok(true));
        assert_eq!(inbox.submit(NEXT), Ok(true));
    }
    let (run_once, mut events) = observe(
        &mut host,
        limits(4, 1),
        Cancellation::new(),
        EntryPoint::Run,
    );
    assert_eq!(
        run_once.await,
        report(1, 1, Exit::Failed(Failure::Cancelled))
    );
    let mut committed = vec![];
    while let Some(p) = events.next().await {
        if let Phase::InputCommitted(kind) = p.phase {
            committed.push(kind);
        }
    }
    assert_eq!(committed, [Steering]);
    assert_eq!(host.sent(), &edit_history()[..1]);
    assert!(matches!(host.history.messages.last(), Some(Message::User(text)) if text=="来源"));
    host.check(&[NEXT], &[FIRST], 0);
    assert_eq!(host.input.lock().unwrap().submit(FIRST), Ok(false));
    assert_eq!(
        host.input.lock().unwrap().submit(Note {
            kind: FollowUp,
            ..FIRST
        }),
        Err(Failure::Duplicate)
    );
    let saved = host.history.messages.clone();
    let previews = host.previews;
    let cut = run(&mut host, limits(3, 0), Cancellation::new()).await;
    assert_eq!(
        cut,
        report(1, 0, Exit::Failed(Failure::Model(CallError::Unavailable)))
    );
    assert!(host.previews > previews);
    assert_eq!(host.history.messages, saved);
    assert_eq!(host.sent().len(), 2);
    host.check(&[NEXT], &[FIRST], 0);
    // 已核实离线调用未提交，分给当前工作一轮，剩下的一轮留给周报。
    assert_eq!(
        run(&mut host, limits(1, 0), Cancellation::new()).await,
        report(1, 0, Exit::Complete)
    );
    assert_eq!(
        continue_after_reply(&mut host, limits(0, 0), Cancellation::new()).await,
        report(0, 0, Exit::Budget)
    );
    host.check(&[NEXT], &[FIRST], 0);
    assert_eq!(
        continue_after_reply(&mut host, limits(1, 0), Cancellation::new()).await,
        report(1, 0, Exit::Complete)
    );
    host.check(&[], &[FIRST, NEXT], 1);
    let prior = edit_history();
    let mut last = prior[1].clone();
    last[2]
        .as_array_mut()
        .unwrap()
        .extend([json!(["done", "ok"]), json!(["user", "周报"])]);
    assert_eq!(
        host.sent(),
        [prior[0].clone(), prior[1].clone(), prior[1].clone(), last]
    );
    assert_eq!(
        host.queues,
        [vec![FIRST, NEXT], vec![NEXT], vec![NEXT], vec![]]
    );
    assert_eq!(host.actions, ["edit"]);
}

#[tokio::test]
async fn unknown_effect_or_failed_input_commit_blocks_sampling() {
    for (execution, storage, why) in [
        (Execution::UnknownResult, false, Failure::Unresolved),
        (Execution::Allow, true, Failure::Storage),
    ] {
        let mut host = Desk::new("编辑", "edit", [Answer::Tool]);
        host.execution = execution;
        host.storage_failure = storage;
        assert_eq!(host.input.lock().unwrap().submit(FIRST), Ok(true));
        let (task, mut events) = observe(
            &mut host,
            limits(2, 1),
            Cancellation::new(),
            EntryPoint::Run,
        );
        assert_eq!(task.await, report(1, 1, Exit::Failed(why)));
        while let Some(p) = events.next().await {
            assert!(!matches!(p.phase, Phase::InputCommitted(_)));
        }
        host.check(&[FIRST], &[], 0);
        assert_eq!(host.sent(), &edit_history()[..1]);
        assert_eq!(host.actions, ["edit"]);
        assert_eq!(host.queues, [vec![FIRST]]);
        assert_eq!(host.history.messages.len(), if storage { 3 } else { 2 });
        assert_eq!(
            matches!(
                host.history.messages.last(),
                Some(Message::Tool { failed: false, .. })
            ),
            storage
        );
    }
}

#[tokio::test]
async fn cancelling_approval_leaves_the_proposal_unpaired() {
    let gate = Arc::new(Steps::default());
    let mut host = Desk::new("编辑", "edit", [Answer::Tool]);
    host.execution = Execution::Pause(gate.clone());
    let input = host.input.clone();
    let stop = Cancellation::new();
    let (result, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(run(&mut host, limits(2, 1), stop.clone()), async {
            gate.awaiting.notified().await;
            assert_eq!(input.lock().unwrap().submit(FIRST), Ok(true));
            stop.cancel();
        })
    })
    .await
    .unwrap();
    assert_eq!(result, report(1, 1, Exit::Failed(Failure::Cancelled)));
    assert!(host.actions.is_empty());
    assert!(matches!(host.history.messages.as_slice(),
        [Message::User(_), Message::Assistant(r)] if r.stop == Stop::ToolUse && r.calls.len() == 1));
    host.check(&[FIRST], &[], 0);
    assert_eq!(host.sent(), &edit_history()[..1]);

    // 反例。仅对已隔离的离线宿主误用 run，严格配对会计一轮但在发送前拒绝。
    let before = host.history.messages.clone();
    let rejected = run(&mut host, limits(1, 0), Cancellation::new()).await;
    assert_eq!(
        rejected,
        report(1, 0, Exit::Failed(Failure::Model(CallError::InvalidInput)))
    );
    assert_eq!(host.sent(), &edit_history()[..1]);
    assert_eq!(host.history.messages, before);
    assert!(host.actions.is_empty());
    host.check(&[FIRST], &[], 0);
}
