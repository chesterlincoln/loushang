// AG02：只用公开接口，从宿主的输入账本和 AI 实际收到的上下文核对消费次数。
use async_trait::async_trait;
use loushang::{
    agent::{
        Control, Exit, Failure, Host, InputKind, Limits, Report, Sample, continue_after_reply, run,
    },
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Context, Message, Output, Part,
        Reply, Request, Stop, Tool, ToolCall,
    },
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use InputKind::{FollowUp, Mailbox, Steering};

enum Response {
    Unavailable,
    Text,
    Truncated,
    Batch(&'static [&'static str]),
}

#[derive(Default)]
struct Wire {
    script: VecDeque<Response>,
    sent: Vec<Value>,
}

struct Local(Arc<Mutex<Wire>>);

#[async_trait]
impl Adapter for Local {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        let users: Vec<_> = request
            .context
            .messages
            .iter()
            .filter_map(|message| match message {
                Message::User(s) => Some(s),
                _ => None,
            })
            .collect();
        Ok(json!({"users":users}))
    }

    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        let next = {
            let mut wire = self.0.lock().unwrap();
            wire.sent.push(prepared["users"].clone());
            wire.script.pop_front().expect("unexpected transmission")
        };
        match next {
            Response::Unavailable => Err(CallError::Unavailable),
            Response::Text => {
                out.emit(Part::Text("done".into())).await?;
                out.emit(Part::End(Stop::Complete)).await
            }
            Response::Truncated => {
                out.emit(Part::Text("partial".into())).await?;
                out.emit(Part::End(Stop::Length)).await
            }
            Response::Batch(ids) => {
                for (index, id) in ids.iter().enumerate() {
                    let index = index as u32;
                    out.emit(Part::ToolStart {
                        index,
                        id: id.to_string(),
                        name: "read".into(),
                    })
                    .await?;
                    out.emit(Part::Arguments {
                        index,
                        fragment: "{}".into(),
                    })
                    .await?;
                }
                out.emit(Part::End(Stop::ToolUse)).await
            }
        }
    }
}

enum Delivery {
    Store(&'static str),
    StoreMany(&'static [&'static str]),
    StoreThenCancel(&'static str),
    FailWhileCancelling,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Poll(InputKind),
    Prepare,
    Commit(Stop),
    Execute,
}

struct Client {
    context: Context,
    wire: Arc<Mutex<Wire>>,
    // (已有提交的回复数、输入来源、操作)，独立模拟各端口的到达时刻。
    pending: Vec<(usize, InputKind, Delivery)>,
    polls: Vec<InputKind>,
    prepared: usize,
    committed: usize,
    executed: Vec<String>,
    outcome: Result<Control, Failure>,
    steps: Vec<Step>,
}
impl Client {
    fn new(script: impl IntoIterator<Item = Response>) -> Self {
        let mut context = Context::user("start");
        context.tools.push(Tool {
            name: "read".into(),
            description: "Read a file".into(),
            parameters: json!({"type":"object","properties":{}}),
        });
        Self {
            context,
            wire: Arc::new(Mutex::new(Wire {
                script: script.into_iter().collect(),
                ..Wire::default()
            })),
            pending: vec![],
            polls: vec![],
            prepared: 0,
            committed: 0,
            executed: vec![],
            outcome: Ok(Control::Continue),
            steps: vec![],
        }
    }
    fn sent(&self) -> Vec<Value> {
        self.wire.lock().unwrap().sent.clone()
    }
}

#[async_trait]
impl Host for Client {
    async fn accept_input(
        &mut self,
        kind: InputKind,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        self.steps.push(Step::Poll(kind));
        self.polls.push(kind);
        let Some(index) = self
            .pending
            .iter()
            .position(|(after, source, _)| *after <= self.committed && *source == kind)
        else {
            return Ok(false);
        };
        let (items, stop) = match &self.pending[index].2 {
            Delivery::Store(text) => (std::slice::from_ref(text), false),
            Delivery::StoreMany(items) => (*items, false),
            Delivery::StoreThenCancel(text) => (std::slice::from_ref(text), true),
            Delivery::FailWhileCancelling => {
                cancel.cancel();
                tokio::task::yield_now().await;
                return Err(Failure::Storage);
            }
        };
        let delivered = !items.is_empty();
        self.context
            .messages
            .extend(items.iter().map(|s| Message::User((*s).into())));
        self.pending.remove(index);
        if stop {
            cancel.cancel();
            tokio::task::yield_now().await;
        }
        Ok(delivered)
    }

    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.steps.push(Step::Prepare);
        self.prepared += 1;
        let model = Catalog::builtin()
            .unwrap()
            .models()
            .find(|m| m.capabilities().stream && m.capabilities().tool_use)
            .unwrap()
            .clone();
        let mut options = CallOptions::with_adapter(Local(self.wire.clone()));
        options.max_attempts = 2;
        Ok(Sample {
            model,
            context: self.context.clone(),
            options,
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.steps.push(Step::Commit(reply.stop));
        self.committed += 1;
        self.context.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        self.steps.push(Step::Execute);
        self.executed.push(call.id.clone());
        let control = self.outcome.clone()?;
        self.context.messages.push(Message::Tool {
            id: call.id.clone(),
            content: "ok".into(),
            failed: false,
        });
        Ok(control)
    }
}

#[tokio::test]
async fn steering_does_not_reset_remaining_tool_budget_or_authorize_a_partial_batch() {
    let mut host = Client::new([Response::Batch(&["a"]), Response::Batch(&["b", "c"])]);
    host.pending = vec![
        (1, Mailbox, Delivery::Store("note")),
        (1, Steering, Delivery::Store("redirect")),
        (1, FollowUp, Delivery::Store("later")),
    ];
    let report = run(
        &mut host,
        Limits { turns: 3, tools: 2 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 1,
            exit: Exit::Budget
        }
    );
    assert_eq!(host.executed, ["a"]);
    assert_eq!(host.committed, 1);
    assert_eq!(host.polls, [Mailbox, Mailbox, Steering]);
    assert_eq!(
        host.sent(),
        [json!(["start"]), json!(["start", "note", "redirect"])]
    );
    assert_eq!(host.pending.len(), 1);
    assert_eq!(host.pending[0].1, FollowUp);
}

#[tokio::test]
async fn retry_of_follow_up_reuses_snapshot_and_consumes_one_turn() {
    let mut host = Client::new([Response::Text, Response::Unavailable, Response::Text]);
    host.pending = vec![
        (1, FollowUp, Delivery::Store("next")),
        (1, FollowUp, Delivery::Store("later")),
    ];
    let one = Limits { turns: 1, tools: 0 };
    assert_eq!(
        run(&mut host, one, Cancellation::new()).await.exit,
        Exit::Complete
    );
    assert_eq!(host.polls, [Mailbox]);
    let report = continue_after_reply(&mut host, one, Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert_eq!(
        host.sent(),
        [
            json!(["start"]),
            json!(["start", "next"]),
            json!(["start", "next"])
        ]
    );
    assert_eq!(host.polls, [Mailbox, Mailbox, Steering, FollowUp]);
    assert_eq!(
        (host.prepared, host.committed, host.pending.len()),
        (2, 2, 1)
    );
}

#[tokio::test]
async fn failed_steering_keeps_prior_delivery_and_storage_error_despite_cancellation() {
    let mut host = Client::new([Response::Text]);
    host.pending = vec![
        (1, Mailbox, Delivery::Store("saved")),
        (1, Steering, Delivery::FailWhileCancelling),
        (1, FollowUp, Delivery::Store("later")),
    ];
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Failed(Failure::Storage)
        }
    );
    assert_eq!(host.polls, [Mailbox, Mailbox, Steering]);
    assert!(matches!(host.context.messages.last(),Some(Message::User(s)) if s=="saved"));
    assert!(matches!(
        host.pending.as_slice(),
        [
            (1, Steering, Delivery::FailWhileCancelling),
            (1, FollowUp, Delivery::Store("later"))
        ]
    ));
    assert_eq!(
        (host.prepared, host.committed, host.pending.len()),
        (1, 1, 2)
    );
}

#[tokio::test]
async fn cancelled_after_delivery_stops_before_steering_and_resume_uses_committed_input_once() {
    let mut host = Client::new([Response::Text, Response::Text]);
    host.pending = vec![
        (1, Mailbox, Delivery::StoreThenCancel("saved")),
        (1, Steering, Delivery::Store("waiting")),
    ];
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Failed(Failure::Cancelled)
        }
    );
    assert_eq!(host.polls, [Mailbox, Mailbox]);
    assert_eq!(
        (host.prepared, host.committed, host.pending.len()),
        (1, 1, 1)
    );
    let resumed = run(
        &mut host,
        Limits { turns: 1, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        resumed,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert_eq!(host.sent(), [json!(["start"]), json!(["start", "saved"])]);
    assert_eq!(host.polls, [Mailbox, Mailbox, Mailbox]);
    assert_eq!(host.pending[0].1, Steering);
}

#[tokio::test]
async fn empty_continuation_and_zero_turn_budget_never_replay_a_reply() {
    let mut host = Client::new([Response::Text]);
    assert_eq!(
        run(
            &mut host,
            Limits { turns: 1, tools: 0 },
            Cancellation::new()
        )
        .await
        .exit,
        Exit::Complete
    );
    let empty = continue_after_reply(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        empty,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert_eq!(host.polls, [Mailbox, Mailbox, Steering, FollowUp]);
    host.pending.push((1, Mailbox, Delivery::Store("waiting")));
    let zero = continue_after_reply(
        &mut host,
        Limits { turns: 0, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        zero,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Budget
        }
    );
    assert_eq!(host.polls, [Mailbox, Mailbox, Steering, FollowUp]);
    assert_eq!(
        (host.prepared, host.committed, host.pending.len()),
        (1, 1, 1)
    );
    assert_eq!(host.sent(), [json!(["start"])]);
}

#[tokio::test]
async fn after_text_checks_notices_and_steering_before_any_follow_up() {
    let mut host = Client::new([
        Response::Text,
        Response::Text,
        Response::Text,
        Response::Text,
    ]);
    host.pending = vec![
        (1, FollowUp, Delivery::Store("later")),
        (1, Steering, Delivery::Store("first")),
        (1, Steering, Delivery::Store("second")),
        (1, Mailbox, Delivery::Store("receipt")),
    ];
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 4,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert_eq!(
        host.polls,
        [
            Mailbox, Mailbox, Steering, Mailbox, Steering, Mailbox, Steering, FollowUp, Mailbox,
            Steering, FollowUp
        ]
    );
    assert_eq!(
        host.sent(),
        [
            json!(["start"]),
            json!(["start", "receipt", "first"]),
            json!(["start", "receipt", "first", "second"]),
            json!(["start", "receipt", "first", "second", "later"])
        ]
    );
    assert!(host.pending.is_empty());
}

#[tokio::test]
async fn mailbox_alone_continues_without_stealing_follow_up() {
    let mut host = Client::new([Response::Text, Response::Text]);
    host.pending = vec![
        (1, Mailbox, Delivery::Store("child")),
        (1, FollowUp, Delivery::Store("later")),
    ];
    let report = run(
        &mut host,
        Limits { turns: 2, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(report.exit, Exit::Complete);
    assert_eq!(host.sent(), [json!(["start"]), json!(["start", "child"])]);
    assert_eq!(host.polls, [Mailbox, Mailbox, Steering]);
    assert_eq!(host.pending.len(), 1);
}

#[tokio::test]
async fn across_follow_up_duplicate_calls_are_never_dispatched_again() {
    let mut host = Client::new([
        Response::Batch(&["old"]),
        Response::Text,
        Response::Batch(&["old"]),
    ]);
    host.pending = vec![(1, FollowUp, Delivery::Store("later"))];
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 3,
            tools: 1,
            exit: Exit::Failed(Failure::Duplicate)
        }
    );
    assert_eq!(
        host.polls,
        [Mailbox, Mailbox, Steering, Mailbox, Steering, FollowUp]
    );
    assert_eq!(host.executed, ["old"]);
    assert_eq!(host.committed, 2);
}

fn with_waiting_inputs(response: Response) -> Client {
    let mut host = Client::new([response]);
    host.pending = vec![
        (1, Mailbox, Delivery::Store("notice")),
        (1, Steering, Delivery::Store("redirect")),
        (1, FollowUp, Delivery::Store("later")),
    ];
    host
}

#[tokio::test]
async fn truncation_commits_partial_text_without_polling_waiting_inputs() {
    let mut host = with_waiting_inputs(Response::Truncated);
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Truncated
        }
    );
    assert_eq!(
        host.steps,
        [
            Step::Poll(Mailbox),
            Step::Prepare,
            Step::Commit(Stop::Length)
        ]
    );
    assert_eq!(host.pending.len(), 3);
    assert_eq!(host.sent(), [json!(["start"])]);
    assert!(
        matches!(host.context.messages.last(), Some(Message::Assistant(reply)) if reply.text == "partial")
    );
}

async fn check_terminal_tool(outcome: Result<Control, Failure>, exit: Exit) -> Client {
    // 末项执行后仍有轮次和工具余额，唯一的停止原因是执行端返回的状态。
    let mut host = with_waiting_inputs(Response::Batch(&["last"]));
    host.outcome = outcome;
    let report = run(&mut host, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 1,
            exit
        }
    );
    assert_eq!(
        host.steps,
        [
            Step::Poll(Mailbox),
            Step::Prepare,
            Step::Commit(Stop::ToolUse),
            Step::Execute
        ]
    );
    assert_eq!(host.pending.len(), 3);
    assert_eq!(host.sent(), [json!(["start"])]);
    assert_eq!(host.executed, ["last"]);
    host
}

#[tokio::test]
async fn explicit_stop_keeps_tool_result_and_leaves_waiting_inputs_untouched() {
    let host = check_terminal_tool(Ok(Control::Stop), Exit::Stopped).await;
    assert!(matches!(host.context.messages.last(), Some(Message::Tool {id, ..}) if id == "last"));
}

#[tokio::test]
async fn unresolved_tool_leaves_waiting_inputs_untouched_without_a_synthetic_result() {
    let host =
        check_terminal_tool(Err(Failure::Unresolved), Exit::Failed(Failure::Unresolved)).await;
    assert!(matches!(
        host.context.messages.as_slice(),
        [Message::User(_), Message::Assistant(_)]
    ));
}

#[tokio::test]
async fn one_steering_delivery_commits_multiple_messages_in_order_for_one_sample() {
    let mut host = Client::new([Response::Text, Response::Text]);
    host.pending = vec![
        (1, Steering, Delivery::StoreMany(&["one", "two"])),
        (1, Steering, Delivery::Store("three")),
        (1, FollowUp, Delivery::Store("later")),
    ];
    let report = run(
        &mut host,
        Limits { turns: 2, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 0,
            exit: Exit::Complete
        }
    );
    assert_eq!(
        host.steps,
        [
            Step::Poll(Mailbox),
            Step::Prepare,
            Step::Commit(Stop::Complete),
            Step::Poll(Mailbox),
            Step::Poll(Steering),
            Step::Prepare,
            Step::Commit(Stop::Complete),
        ]
    );
    assert_eq!(
        host.sent(),
        [json!(["start"]), json!(["start", "one", "two"])]
    );
    assert!(matches!(
        host.pending.as_slice(),
        [
            (_, Steering, Delivery::Store("three")),
            (_, FollowUp, Delivery::Store("later"))
        ]
    ));
}

#[tokio::test]
async fn observation_marks_inputs_only_after_delivery_even_on_a_later_error() {
    use loushang::agent::{EntryPoint, Phase, observe};
    let mut host = Client::new([Response::Text]);
    host.pending = vec![
        (1, Mailbox, Delivery::Store("notice")),
        (1, Steering, Delivery::FailWhileCancelling),
    ];
    let (task, mut reader) = observe(
        &mut host,
        Limits::default(),
        Cancellation::new(),
        EntryPoint::Run,
    );
    let report = task.await;
    assert_eq!(report.exit, Exit::Failed(Failure::Storage));
    let mut phases = vec![];
    while let Some(event) = reader.next().await {
        phases.push(event.phase);
    }
    assert!(phases.ends_with(&[
        Phase::ReplyCommitted(Stop::Complete),
        Phase::InputCommitted(Mailbox),
        Phase::Finished(report.exit)
    ]));
    assert!(!phases.contains(&Phase::InputCommitted(Steering)));
}
