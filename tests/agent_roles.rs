//! 两个独立的消费者共用公开驱动。工具在内存中提交，无真实写入。
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{sync::Notify, time::timeout};

#[derive(Clone, Copy)]
enum Case {
    Normal,
    Foreign,
    Pending,
    Conflict,
    Revoke,
}

// 独立构造预期历史，不能只检查投影后的 User 消息。
fn check_batch(tool: &str, messages: &[Message], results: usize) {
    assert_eq!(messages[0], Message::User(tool.into()));
    let Message::Assistant(reply) = &messages[1] else {
        panic!("missing batch")
    };
    assert_eq!(reply.stop, Stop::ToolUse);
    assert!(reply.text.is_empty() && reply.images.is_empty() && reply.reasoning.is_empty());
    assert_eq!(reply.calls.len(), 3);
    for (index, id) in ["z", "a", "b"].into_iter().enumerate() {
        let call = &reply.calls[index];
        assert_eq!(call.id, id);
        assert_eq!(call.name, tool);
        assert_eq!(call.arguments, json!({"record":index}));
        if index < results {
            assert_eq!(
                messages[index + 2],
                Message::Tool {
                    id: id.into(),
                    content: format!("{tool}/{id}"),
                    failed: false
                },
                "wrong tool result for {tool}/{id}"
            );
        }
    }
}

fn check_history(tool: &str, messages: &[Message], answers: usize, pending: bool) {
    assert_eq!(messages.len(), 5 + 2 * answers + usize::from(pending));
    check_batch(tool, messages, 3);
    let mut inputs = vec![tool.to_owned()];
    for (i, id) in ["99", "20", "01"]
        .into_iter()
        .enumerate()
        .take(answers + usize::from(pending))
    {
        let text = format!("{tool}:{id}");
        assert_eq!(messages[5 + 2 * i], Message::User(text.clone()));
        inputs.push(text);
        if i < answers {
            let Message::Assistant(reply) = &messages[6 + 2 * i] else {
                panic!("missing answer")
            };
            assert_eq!(reply.stop, Stop::Complete);
            assert_eq!(reply.text, json!(inputs).to_string());
            assert!(
                reply.calls.is_empty() && reply.images.is_empty() && reply.reasoning.is_empty()
            );
        }
    }
}

struct Batch {
    tool: &'static str,
    case: Case,
    sends: Arc<AtomicUsize>,
}
#[async_trait::async_trait]
impl Adapter for Batch {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let ctx = request.context;
        assert_eq!(ctx.system.as_deref(), Some(self.tool));
        assert_eq!(ctx.tools.len(), 1);
        assert_eq!(ctx.tools[0].name, self.tool);
        assert!(matches!(&ctx.messages[0], Message::User(text) if text == self.tool));
        let sent = self.sends.load(Ordering::SeqCst);
        if sent == 0 {
            assert_eq!(ctx.messages.len(), 1);
        } else {
            check_history(self.tool, &ctx.messages, sent - 1, true);
        }
        let inputs: Vec<_> = ctx
            .messages
            .iter()
            .filter_map(|m| match m {
                Message::User(s) => Some(s.as_str()),
                _ => None,
            })
            .collect();
        Ok(json!(inputs))
    }
    async fn send(&self, value: &Value, out: &Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
        if *value != json!([self.tool]) {
            out.emit(Part::Text(value.to_string())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        for (index, id) in ["z", "a", "b"].into_iter().enumerate() {
            let name = if index == 1 && matches!(self.case, Case::Foreign) {
                "edit"
            } else {
                self.tool
            };
            let index = index as u32;
            out.emit(Part::ToolStart {
                index,
                id: id.into(),
                name: name.into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: json!({"record":index}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

struct Session {
    tool: &'static str,
    case: Case,
    context: Context,
    used: HashSet<String>,
    queue: Vec<(InputKind, &'static str)>,
    log: Vec<String>,
    allowed: bool,
    entered: Vec<String>,
    records: Vec<String>,
    checked: Vec<InputKind>,
    sends: Arc<AtomicUsize>,
    previews: Vec<usize>,
    pause: Option<(Arc<Notify>, Cancellation)>,
}

impl Session {
    fn new(tool: &'static str, case: Case) -> Self {
        let mut context = Context::user(tool);
        context.system = Some(tool.into());
        context.tools.push(Tool {
            name: tool.into(), description:"Process record".into(),
            parameters: json!({"type":"object","properties":{"record":{"type":"integer"}},"required":["record"]}),
        });
        let mut used = HashSet::new();
        if matches!(case, Case::Conflict) {
            // 历史摘要已裁掉旧提案，宿主仍保留不同参数的旧调用 ID。
            used.insert("a".into());
        }
        Self {
            tool,
            case,
            context,
            used,
            queue: vec![],
            log: vec![],
            allowed: true,
            entered: vec![],
            records: vec![],
            checked: vec![],
            sends: Arc::default(),
            previews: vec![],
            pause: None,
        }
    }
    fn replies(&self) -> Vec<Value> {
        self.context
            .messages
            .iter()
            .filter_map(|m| match m {
                Message::Assistant(r) if r.stop == Stop::Complete => {
                    Some(serde_json::from_str(&r.text).unwrap())
                }
                _ => None,
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl Host for Session {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.log.push("prepare".into());
        if let Some((entered, stop)) = self.pause.take() {
            entered.notify_one();
            stop.cancelled().await;
            self.log.push("released".into());
        }
        self.previews.push(0);
        Ok(Sample {
            model: Catalog::builtin()
                .unwrap()
                .resolve("deepseek:deepseek-v4-pro")
                .unwrap()
                .clone(),
            context: self.context.clone(),
            options: CallOptions::with_adapter(Batch {
                tool: self.tool,
                case: self.case,
                sends: self.sends.clone(),
            }),
        })
    }
    fn display(&mut self, _: Event) {
        *self.previews.last_mut().unwrap() += 1;
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        if reply.calls.iter().any(|c| self.used.contains(&c.id)) {
            return Err(Failure::Duplicate);
        }
        self.used.extend(reply.calls.iter().map(|c| c.id.clone()));
        self.log.push("commit".into());
        self.context.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        assert!(self.used.contains(&call.id));
        assert_eq!(call.name, self.tool);
        self.entered.push(call.id.clone());
        self.log.push(format!("start {}", call.id));
        if call.id == "a" && !matches!(self.case, Case::Revoke) {
            // 第二项等待时收到两条补充和一条后续。应用 ID 与接收顺序相反。
            self.queue.extend([
                (InputKind::FollowUp, "01"),
                (InputKind::Steering, "99"),
                (InputKind::Steering, "20"),
            ]);
            tokio::task::yield_now().await;
            if matches!(self.case, Case::Pending) {
                return Err(Failure::Unresolved);
            }
        }
        // 从最新许可做决定，不把已经提交的提案当作执行权。
        if !self.allowed {
            self.context.messages.push(Message::Tool {
                id: call.id.clone(),
                content: "revoked".into(),
                failed: true,
            });
            self.log.push(format!("denied {}", call.id));
            return Ok(Control::Stop);
        }
        // 内存中的编辑动作，独立于主机的端口日志和返回给模型的消息。
        if call.name == "edit" {
            self.records.push(call.id.clone());
        }
        self.context.messages.push(Message::Tool {
            id: call.id.clone(),
            content: format!("{}/{}", self.tool, call.id),
            failed: false,
        });
        self.log.push(format!("done {}", call.id));
        if call.id == "z" && matches!(self.case, Case::Revoke) {
            self.allowed = false;
            self.log.push("revoked".into());
        }
        Ok(Control::Continue)
    }
    async fn accept_input(&mut self, kind: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        self.checked.push(kind);
        let Some(pos) = self.queue.iter().position(|(k, _)| *k == kind) else {
            return Ok(false);
        };
        let (_, id) = self.queue[pos];
        self.context
            .messages
            .push(Message::User(format!("{}:{id}", self.tool)));
        self.log.push(id.into());
        self.queue.remove(pos);
        Ok(true)
    }
}

#[tokio::test]
async fn concurrent_roles_keep_history_tools_inputs_and_credits_separate() {
    let mut editor = Session::new("edit", Case::Normal);
    let mut reader = Session::new("read", Case::Normal);
    let (write, read) = tokio::join!(
        run(
            &mut editor,
            Limits { turns: 4, tools: 3 },
            Cancellation::new()
        ),
        run(
            &mut reader,
            Limits { turns: 2, tools: 3 },
            Cancellation::new()
        )
    );
    assert_eq!(
        write,
        Report {
            turns: 4,
            tools: 3,
            exit: Exit::Complete
        }
    );
    assert_eq!(
        read,
        Report {
            turns: 2,
            tools: 3,
            exit: Exit::Complete
        }
    );
    let initial = [
        "prepare", "commit", "start z", "done z", "start a", "done a", "start b", "done b", "99",
        "prepare", "commit",
    ];
    assert_eq!(reader.log, initial);
    assert_eq!(editor.entered, ["z", "a", "b"]);
    assert_eq!(editor.records, ["z", "a", "b"]);
    assert_eq!(reader.entered, ["z", "a", "b"]);
    assert!(reader.records.is_empty());
    assert_eq!(&editor.log[..initial.len()], initial);
    assert!(editor.queue.is_empty());
    assert_eq!(
        editor.replies(),
        [
            json!(["edit", "edit:99"]),
            json!(["edit", "edit:99", "edit:20"]),
            json!(["edit", "edit:99", "edit:20", "edit:01"])
        ]
    );
    assert_eq!(reader.replies(), [json!(["read", "read:99"])]);
    assert_eq!(
        reader.queue,
        [(InputKind::FollowUp, "01"), (InputKind::Steering, "20")]
    );
    let next = continue_after_reply(
        &mut reader,
        Limits { turns: 2, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        next,
        Report {
            turns: 2,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert!(reader.queue.is_empty());
    assert_eq!(
        reader.replies(),
        [
            json!(["read", "read:99"]),
            json!(["read", "read:99", "read:20"]),
            json!(["read", "read:99", "read:20", "read:01"])
        ]
    );
}

#[tokio::test]
async fn wrong_role_duplicate_or_insufficient_budget_blocks_even_the_first_item() {
    for (case, tools, exit) in [
        (
            Case::Foreign,
            3,
            Exit::Failed(Failure::Model(CallError::Protocol)),
        ),
        (Case::Conflict, 3, Exit::Failed(Failure::Duplicate)),
        (Case::Normal, 2, Exit::Budget),
    ] {
        let mut session = Session::new("read", case);
        let original_messages = session.context.messages.clone();
        let original_ids = session.used.clone();
        let result = run(
            &mut session,
            Limits { turns: 2, tools },
            Cancellation::new(),
        )
        .await;
        assert_eq!(
            result,
            Report {
                turns: 1,
                tools: 0,
                exit
            }
        );
        assert_eq!(session.log, ["prepare"]);
        assert!(session.entered.is_empty());
        assert!(session.records.is_empty());
        assert_eq!(session.sends.load(Ordering::SeqCst), 1);
        assert_eq!(session.context.messages.len(), 1);
        assert_eq!(session.context.messages, original_messages);
        assert_eq!(session.used, original_ids);
    }
}

#[tokio::test]
async fn unconfirmed_second_call_preserves_first_result_and_every_queued_input() {
    let mut session = Session::new("edit", Case::Pending);
    let (task, mut events) = observe(
        &mut session,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let report = task.await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 2,
            exit: Exit::Failed(Failure::Unresolved)
        }
    );
    assert_eq!(
        session.log,
        ["prepare", "commit", "start z", "done z", "start a"]
    );
    assert_eq!(
        session.queue,
        [
            (InputKind::FollowUp, "01"),
            (InputKind::Steering, "99"),
            (InputKind::Steering, "20")
        ]
    );
    assert!(
        matches!(session.context.messages.as_slice(), [_,Message::Assistant(r),Message::Tool {id,failed:false,..}] if id=="z" && r.calls.len()==3)
    );
    check_batch("edit", &session.context.messages, 1);
    assert_eq!(session.entered, ["z", "a"]);
    // 这里仅核对内存替身的编辑记录，未决调用的外部效果仍需核实。
    assert_eq!(session.records, ["z"]);
    assert_eq!(session.sends.load(Ordering::SeqCst), 1);
    assert_eq!(session.checked, [InputKind::Mailbox]);
    let mut order = vec![];
    while let Some(event) = events.next().await {
        match event.phase {
            Phase::ToolReturned(_)
            | Phase::ToolDispatched
            | Phase::ReplyCommitted(_)
            | Phase::InputCommitted(_)
            | Phase::Finished(_) => order.push(event.phase),
            _ => {}
        }
    }
    assert_eq!(
        order,
        [
            Phase::ReplyCommitted(Stop::ToolUse),
            Phase::ToolDispatched,
            Phase::ToolReturned(Ok(Control::Continue)),
            Phase::ToolDispatched,
            Phase::ToolReturned(Err(Failure::Unresolved)),
            Phase::Finished(report.exit)
        ]
    );
}

#[tokio::test]
async fn cooperative_prepare_waits_on_its_own_copy_of_the_run_signal() {
    let mut session = Session::new("read", Case::Normal);
    let entered = Arc::new(Notify::new());
    let stop = Cancellation::new();
    session.pause = Some((entered.clone(), stop.clone()));
    let (report, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(run(&mut session, Limits::default(), stop.clone()), async {
            entered.notified().await;
            stop.cancel();
        })
    })
    .await
    .unwrap();
    assert_eq!(
        report,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Failed(Failure::Cancelled)
        }
    );
    assert_eq!(session.log, ["prepare", "released"]);
    assert_eq!(session.sends.load(Ordering::SeqCst), 0);
}

// 只在此有界场景中完整读取。独立核对每个游标从零开始的有序通知、
// 实际送达的 display 次数，以及宿主逐项提交记录和实际调用数。
async fn verify_observed(
    host: &Session,
    mut events: RunMonitor,
    report: Report,
    prior_turns: usize,
    turns: u16,
) {
    let tools = if prior_turns == 0 { 3 } else { 0 };
    assert_eq!(
        report,
        Report {
            turns,
            tools,
            exit: Exit::Complete
        }
    );
    let total = prior_turns + usize::from(turns);
    assert_eq!(host.sends.load(Ordering::SeqCst), total);
    check_history(host.tool, &host.context.messages, total - 1, false);
    let mut log = vec![
        "prepare", "commit", "start z", "done z", "start a", "done a", "start b", "done b",
    ];
    for id in ["99", "20", "01"].into_iter().take(total - 1) {
        log.extend([id, "prepare", "commit"]);
    }
    assert_eq!(host.log, log);
    let mut expected = vec![(Phase::Ready, 0, 0), (Phase::Started, 0, 0)];
    let mut dispatched = 0;
    for turn in 1..=turns {
        let sample = prior_turns + usize::from(turn - 1);
        if sample > 0 {
            let kind = if sample == 3 {
                InputKind::FollowUp
            } else {
                InputKind::Steering
            };
            expected.push((Phase::InputCommitted(kind), turn - 1, dispatched));
        }
        expected.push((Phase::Preparing, turn - 1, dispatched));
        expected.push((Phase::Sampling, turn, dispatched));
        assert!(host.previews[sample] > 0);
        for _ in 0..host.previews[sample] {
            expected.push((Phase::Preview, turn, dispatched));
        }
        if sample == 0 {
            expected.push((Phase::ReplyCommitted(Stop::ToolUse), turn, 0));
            for count in 1..=3 {
                expected.push((Phase::ToolDispatched, turn, count));
                expected.push((Phase::ToolReturned(Ok(Control::Continue)), turn, count));
            }
            dispatched = 3;
        } else {
            expected.push((Phase::ReplyCommitted(Stop::Complete), turn, dispatched));
        }
    }
    expected.push((Phase::Finished(Exit::Complete), turns, tools));
    for (index, mark) in expected.into_iter().enumerate() {
        let item = events.next().await.unwrap();
        assert_eq!(item.sequence, index as u64);
        assert_eq!(
            (item.phase, item.turns, item.tools),
            mark,
            "wrong event for {} at {index}",
            host.tool
        );
    }
    assert_eq!(events.next().await, None);
}

#[tokio::test]
async fn observed_roles_verify_all_messages_and_events_across_resume() {
    let mut editor = Session::new("edit", Case::Normal);
    let mut reader = Session::new("read", Case::Normal);
    let (write, wa) = observe(
        &mut editor,
        Limits { turns: 3, tools: 3 },
        Cancellation::new(),
        EntryPoint::Run,
    );
    let (read, ra) = observe(
        &mut reader,
        Limits { turns: 2, tools: 3 },
        Cancellation::new(),
        EntryPoint::Run,
    );
    let (a, b) = tokio::join!(write, read);
    verify_observed(&editor, wa, a, 0, 3).await;
    verify_observed(&reader, ra, b, 0, 2).await;
    assert_eq!(editor.queue, [(InputKind::FollowUp, "01")]);
    assert_eq!(
        reader.queue,
        [(InputKind::FollowUp, "01"), (InputKind::Steering, "20")]
    );

    let (write, wb) = observe(
        &mut editor,
        Limits { turns: 1, tools: 0 },
        Cancellation::new(),
        EntryPoint::AfterReply,
    );
    let (read, rb) = observe(
        &mut reader,
        Limits { turns: 2, tools: 0 },
        Cancellation::new(),
        EntryPoint::AfterReply,
    );
    let (a, b) = tokio::join!(write, read);
    verify_observed(&editor, wb, a, 3, 1).await;
    verify_observed(&reader, rb, b, 2, 2).await;
    assert!(editor.queue.is_empty() && reader.queue.is_empty());
}

// tools 计进入端口的次数，包含已提交的拒绝。实际编辑只计记录变更。
#[tokio::test]
async fn revocation_after_first_commit_blocks_the_next_effect_and_stops_the_batch() {
    let mut host = Session::new("edit", Case::Revoke);
    assert!(host.allowed);
    host.queue.push((InputKind::Steering, "99"));
    let (task, mut events) = observe(
        &mut host,
        Limits { turns: 2, tools: 3 },
        Cancellation::new(),
        EntryPoint::Run,
    );
    let report = task.await;
    assert_eq!(host.records, ["z"], "unauthorized effect after revocation");
    assert!(!host.allowed);
    assert_eq!(host.entered, ["z", "a"]);
    assert_eq!(
        host.log,
        [
            "prepare", "commit", "start z", "done z", "revoked", "start a", "denied a"
        ]
    );
    assert_eq!(host.sends.load(Ordering::SeqCst), 1);
    assert_eq!(host.checked, [InputKind::Mailbox]);
    assert_eq!(host.queue, [(InputKind::Steering, "99")]);
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 2,
            exit: Exit::Stopped
        }
    );

    // z、a、b 的签名均通过预检并整批提交。保留首项结果、第二项明确拒绝，
    // 不为尚未交付的 b 伪造结果，也不能拿不完整批次直接重新采样。
    assert_eq!(host.context.messages.len(), 4);
    check_batch("edit", &host.context.messages, 1);
    assert_eq!(
        host.context.messages[3],
        Message::Tool {
            id: "a".into(),
            content: "revoked".into(),
            failed: true,
        }
    );
    assert_eq!(
        host.used,
        HashSet::from(["z".into(), "a".into(), "b".into()])
    );
    let mut expected = vec![
        (Phase::Ready, 0, 0),
        (Phase::Started, 0, 0),
        (Phase::Preparing, 0, 0),
        (Phase::Sampling, 1, 0),
    ];
    assert_eq!(host.previews.len(), 1);
    assert!(host.previews[0] > 0);
    expected.extend(vec![(Phase::Preview, 1, 0); host.previews[0]]);
    expected.extend([
        (Phase::ReplyCommitted(Stop::ToolUse), 1, 0),
        (Phase::ToolDispatched, 1, 1),
        (Phase::ToolReturned(Ok(Control::Continue)), 1, 1),
        (Phase::ToolDispatched, 1, 2),
        (Phase::ToolReturned(Ok(Control::Stop)), 1, 2),
        (Phase::Finished(Exit::Stopped), 1, 2),
    ]);
    for (sequence, mark) in expected.into_iter().enumerate() {
        let item = events.next().await.unwrap();
        assert_eq!(item.sequence, sequence as u64);
        assert_eq!((item.phase, item.turns, item.tools), mark);
    }
    assert_eq!(events.next().await, None);
}
