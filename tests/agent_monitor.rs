// AG03：只从公开的运行报告、只读进度和宿主收据核对边界。
use InputKind::{FollowUp, Mailbox, Steering};
use Phase::{
    Abandoned, Finished, Preparing, Preview, Ready, ReplyCommitted, Sampling, Started,
    ToolDispatched, ToolReturned,
};
use async_trait::async_trait;
use loushang::{
    agent::{
        Control, EntryPoint, Exit, Failure, Host, InputKind, Limits, Phase, Progress, Report,
        RunMonitor, Sample, observe, run,
    },
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Context, Event, Message, Output,
        Part, Reply, Request, Stop, Tool, ToolCall,
    },
};
use serde_json::{Value, json};
use std::{
    future::{pending, ready},
    sync::Arc,
    time::Duration,
};
use tokio::{sync::Notify, time::timeout};

const ONE: Limits = Limits { turns: 1, tools: 2 };
const WAIT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
enum Case {
    Text,
    Flood,
    Broken,
    Storage,
    CancelAtCommit,
    Tool,
    PendingTool,
}

struct Stream(Case, Arc<Notify>);
#[async_trait]
impl Adapter for Stream {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        match self.0 {
            Case::Tool | Case::PendingTool => {
                out.emit(Part::ToolStart {
                    index: 0,
                    id: "job".into(),
                    name: "lookup".into(),
                })
                .await?;
                out.emit(Part::Arguments {
                    index: 0,
                    fragment: "{}".into(),
                })
                .await?;
                out.emit(Part::End(Stop::ToolUse)).await
            }
            Case::Broken => {
                out.emit(Part::Text("partial".into())).await?;
                // 确认宿主看到预览，再报告传输结果未知。
                self.1.notified().await;
                Err(CallError::OutcomeUnknown)
            }
            _ => {
                let count = if matches!(self.0, Case::Flood) {
                    100
                } else {
                    1
                };
                for _ in 0..count {
                    out.emit(Part::Text("x".into())).await?;
                }
                out.emit(Part::End(Stop::Complete)).await
            }
        }
    }
}

struct Client {
    case: Case,
    cancel: Cancellation,
    shown: Arc<Notify>,
    polls: Vec<InputKind>,
    log: Vec<Message>,
    previews: usize,
    attempted: usize,
    entered: usize,
}
impl Client {
    fn new(case: Case) -> Self {
        Self {
            case,
            cancel: Cancellation::new(),
            shown: Arc::default(),
            polls: vec![],
            log: vec![Message::User("start".into())],
            previews: 0,
            attempted: 0,
            entered: 0,
        }
    }
    fn observe(
        &mut self,
        limits: Limits,
        entry: EntryPoint,
    ) -> (impl Future<Output = Report> + '_, RunMonitor) {
        let cancel = self.cancel.clone();
        observe(self, limits, cancel, entry)
    }
}
#[async_trait]
impl Host for Client {
    async fn accept_input(&mut self, kind: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        self.polls.push(kind);
        // 完成提交后有新通知待取，能暴露错误的额外消费。
        if matches!(self.case, Case::CancelAtCommit | Case::Tool)
            && self.log.len() > 1
            && kind == Mailbox
        {
            self.log.push(Message::User("notice".into()));
            return Ok(true);
        }
        Ok(false)
    }
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .unwrap()
            .models()
            .find(|m| m.capabilities().stream && m.capabilities().tool_use)
            .unwrap()
            .clone();
        let context = Context {
            messages: self.log.clone(),
            tools: vec![Tool {
                name: "lookup".into(),
                description: "Lookup".into(),
                parameters: json!({"type":"object","properties":{}}),
            }],
            ..Context::default()
        };
        Ok(Sample {
            model,
            context,
            options: CallOptions::with_adapter(Stream(self.case, self.shown.clone())),
        })
    }
    fn display(&mut self, _: Event) {
        self.previews += 1;
        self.shown.notify_one();
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.attempted += 1;
        if matches!(self.case, Case::Storage) {
            return Err(Failure::Storage);
        }
        self.log.push(reply.clone().into());
        if matches!(self.case, Case::CancelAtCommit) {
            self.cancel.cancel();
            tokio::task::yield_now().await;
        }
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        self.entered += 1;
        if matches!(self.case, Case::PendingTool) {
            pending::<()>().await;
        }
        self.log.push(Message::Tool {
            id: call.id.clone(),
            content: "ok".into(),
            failed: false,
        });
        Ok(Control::Continue)
    }
}

type Mark = (u64, u16, u16, Phase);
fn mark(p: Progress) -> Mark {
    (p.sequence, p.turns, p.tools, p.phase)
}
async fn drain(reader: &mut RunMonitor) -> Vec<Mark> {
    timeout(WAIT, async {
        let mut seen = vec![];
        while let Some(p) = reader.next().await {
            seen.push(mark(p));
        }
        assert!(reader.next().await.is_none());
        assert_eq!(seen.last(), Some(&mark(reader.snapshot())));
        seen
    })
    .await
    .expect("observer must close after termination")
}
async fn check(reader: &mut RunMonitor, phases: Vec<Phase>) {
    let (mut turns, mut tools) = (0, 0);
    let expected: Vec<Mark> = phases
        .into_iter()
        .enumerate()
        .map(|(i, phase)| {
            turns += u16::from(phase == Sampling);
            tools += u16::from(phase == ToolDispatched);
            (i as u64, turns, tools, phase)
        })
        .collect();
    assert_eq!(drain(reader).await, expected);
}

#[tokio::test]
async fn slow_reader_detects_gap_and_snapshot_does_not_consume_retained_events() {
    let mut host = Client::new(Case::Flood);
    let (drive, mut reader) = host.observe(ONE, EntryPoint::Run);
    assert_eq!(mark(reader.next().await.unwrap()), (0, 0, 0, Ready));
    assert_eq!(
        timeout(WAIT, drive).await.unwrap(),
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert_eq!(host.previews, 100);
    let last = mark(reader.snapshot());
    assert_eq!(last, (105, 1, 0, Finished(Exit::Complete)));
    let retained = drain(&mut reader).await;
    assert_eq!(retained.len(), 64);
    assert!(retained[0].0 > 1);
    for (offset, event) in retained.iter().enumerate() {
        let n = 42 + offset as u64;
        let phase = match n {
            104 => ReplyCommitted(Stop::Complete),
            105 => Finished(Exit::Complete),
            _ => Preview,
        };
        assert_eq!(*event, (n, 1, 0, phase));
    }
    assert_eq!(mark(reader.snapshot()), last);
}

#[tokio::test]
async fn clone_copies_cursor_and_cancelling_a_pending_read_consumes_nothing() {
    let mut host = Client::new(Case::Text);
    let (drive, mut reader) = host.observe(ONE, EntryPoint::Run);
    assert_eq!(mark(reader.next().await.unwrap()), (0, 0, 0, Ready));
    let mut other = reader.clone();
    tokio::select! {
        biased;
        _=reader.next()=>panic!("no update before driving"),
        _=ready(())=>{}
    }
    assert_eq!(drive.await.exit, Exit::Complete);
    let seen = drain(&mut reader).await;
    assert_eq!(
        seen,
        [
            (1, 0, 0, Started),
            (2, 0, 0, Preparing),
            (3, 1, 0, Sampling),
            (4, 1, 0, Preview),
            (5, 1, 0, ReplyCommitted(Stop::Complete)),
            (6, 1, 0, Finished(Exit::Complete)),
        ]
    );
    assert_eq!(drain(&mut other).await, seen);
}

#[tokio::test]
async fn disconnect_all_observers_does_not_cancel_or_change_effects() {
    let mut plain = Client::new(Case::Tool);
    let expected = run(&mut plain, ONE, Cancellation::new()).await;
    let mut host = Client::new(Case::Tool);
    let (drive, reader) = host.observe(ONE, EntryPoint::Run);
    drop(reader);
    assert_eq!(timeout(WAIT, drive).await.unwrap(), expected);
    assert_eq!(host.polls, plain.polls);
    assert_eq!((host.entered, host.attempted), (1, 1));
    assert_eq!(host.log, plain.log);
}

#[tokio::test]
async fn dropping_unpolled_future_abandons_without_host_callbacks() {
    let mut host = Client::new(Case::Text);
    let (drive, mut reader) = host.observe(ONE, EntryPoint::Run);
    assert_eq!(mark(reader.snapshot()), (0, 0, 0, Ready));
    drop(drive);
    check(&mut reader, vec![Ready, Abandoned]).await;
    assert!(host.polls.is_empty());
    assert_eq!(host.attempted, 0);
}

#[tokio::test]
async fn dropping_during_tool_does_not_publish_a_return_or_a_final_report() {
    let mut host = Client::new(Case::PendingTool);
    let (drive, mut reader) = host.observe(ONE, EntryPoint::Run);
    let mut drive = Box::pin(drive);
    let mut live = reader.clone();
    timeout(WAIT, async {
        tokio::select! {
            _=&mut drive=>panic!("tool is still in flight"),
            _=async{while live.next().await.unwrap().phase!=ToolDispatched{}}=>{}
        }
    })
    .await
    .unwrap();
    assert_eq!(mark(reader.snapshot()), (7, 1, 1, ToolDispatched));
    drop(drive);
    check(
        &mut reader,
        vec![
            Ready,
            Started,
            Preparing,
            Sampling,
            Preview,
            Preview,
            ReplyCommitted(Stop::ToolUse),
            ToolDispatched,
            Abandoned,
        ],
    )
    .await;
    assert_eq!(host.entered, 1);
    assert_eq!(host.log.len(), 2);
    assert_eq!(host.polls, [Mailbox]);
}

#[tokio::test]
async fn empty_after_reply_checks_sources_but_does_not_prepare() {
    let mut host = Client::new(Case::Text);
    assert_eq!(
        run(&mut host, ONE, Cancellation::new()).await.exit,
        Exit::Complete
    );
    host.polls.clear();
    let (drive, mut reader) = host.observe(ONE, EntryPoint::AfterReply);
    assert_eq!(
        drive.await,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Complete
        }
    );
    check(&mut reader, vec![Ready, Started, Finished(Exit::Complete)]).await;
    assert_eq!(host.polls, [Mailbox, Steering, FollowUp]);
    assert_eq!(host.attempted, 1);
}

#[tokio::test]
async fn pre_cancel_and_zero_budget_start_and_finish_before_delivery() {
    for (turns, exit) in [(1, Exit::Failed(Failure::Cancelled)), (0, Exit::Budget)] {
        let mut host = Client::new(Case::Text);
        if turns > 0 {
            host.cancel.cancel();
        }
        let (drive, mut reader) = host.observe(Limits { turns, ..ONE }, EntryPoint::Run);
        assert_eq!(
            drive.await,
            Report {
                turns: 0,
                tools: 0,
                exit: exit.clone()
            }
        );
        check(&mut reader, vec![Ready, Started, Finished(exit)]).await;
        assert!(host.polls.is_empty());
        assert_eq!(host.attempted, 0);
    }
}

#[tokio::test]
async fn broken_stream_and_failed_storage_never_advertise_a_committed_reply() {
    for (case, failure, attempts) in [
        (Case::Broken, Failure::Model(CallError::OutcomeUnknown), 0),
        (Case::Storage, Failure::Storage, 1),
    ] {
        let mut host = Client::new(case);
        let (drive, mut reader) = host.observe(Limits::default(), EntryPoint::Run);
        let exit = Exit::Failed(failure);
        assert_eq!(
            timeout(WAIT, drive).await.unwrap(),
            Report {
                turns: 1,
                tools: 0,
                exit: exit.clone()
            }
        );
        check(
            &mut reader,
            vec![Ready, Started, Preparing, Sampling, Preview, Finished(exit)],
        )
        .await;
        assert_eq!(host.polls, [Mailbox]);
        assert_eq!(
            (host.previews, host.attempted, host.log.len()),
            (1, attempts, 1)
        );
    }
}

#[tokio::test]
async fn cancellation_at_text_commit_keeps_complete_without_polling_again() {
    let mut host = Client::new(Case::CancelAtCommit);
    let (drive, mut reader) = host.observe(Limits::default(), EntryPoint::Run);
    assert_eq!(
        drive.await,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Complete
        }
    );
    check(
        &mut reader,
        vec![
            Ready,
            Started,
            Preparing,
            Sampling,
            Preview,
            ReplyCommitted(Stop::Complete),
            Finished(Exit::Complete),
        ],
    )
    .await;
    assert!(host.cancel.is_cancelled());
    assert_eq!(host.polls, [Mailbox]);
    assert_eq!(host.log.len(), 2);
}

#[tokio::test]
async fn final_tool_continue_exhausts_turns_without_polling_again() {
    let mut host = Client::new(Case::Tool);
    let (drive, mut reader) = host.observe(ONE, EntryPoint::Run);
    assert_eq!(
        drive.await,
        Report {
            turns: 1,
            tools: 1,
            exit: Exit::Budget
        }
    );
    check(
        &mut reader,
        vec![
            Ready,
            Started,
            Preparing,
            Sampling,
            Preview,
            Preview,
            ReplyCommitted(Stop::ToolUse),
            ToolDispatched,
            ToolReturned(Ok(Control::Continue)),
            Finished(Exit::Budget),
        ],
    )
    .await;
    assert_eq!(host.polls, [Mailbox]);
    assert_eq!(host.entered, 1);
    assert!(matches!(host.log.last(),Some(Message::Tool{id,..}) if id=="job"));
}
