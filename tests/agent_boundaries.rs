// AG01-R2，独立宿主通过公开接口注入故障。同步点控制时序，超时仅防挂死。
use async_trait::async_trait;
use loushang::{
    agent::{Control, Exit, Failure, Host, Limits, Report, Sample, run},
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Context, Message, Output, Part,
        Reply, Request, Stop, Tool, ToolCall,
    },
};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::{sync::Notify, time::timeout};

#[derive(Default)]
struct Gate {
    started: Notify,
    release: Notify,
}
#[derive(Clone)]
enum Scenario {
    Paused(Arc<Gate>),
    CommitFails,
    Unresolved,
    Reuse,
}
struct Transport(Scenario, Arc<AtomicUsize>);
#[async_trait]
impl Adapter for Transport {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(json!({}))
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.1.fetch_add(1, Ordering::SeqCst);
        if let Scenario::Paused(gate) = &self.0 {
            out.emit(Part::Text("preview".into())).await?;
            gate.started.notify_one();
            gate.release.notified().await;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        for index in 0..3 {
            out.emit(Part::ToolStart {
                index,
                id: format!("op{index}"),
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
struct Client {
    mode: Scenario,
    run_token: Cancellation,
    sample: Cancellation,
    sent: Arc<AtomicUsize>,
    prepares: usize,
    commits: usize,
    entered: Vec<String>,
    journal: Context,
}
impl Client {
    fn new(mode: Scenario, sample: Cancellation) -> Self {
        let mut journal = Context::user("inspect");
        journal.tools.push(Tool {
            name: "read".into(),
            description: "Read a record".into(),
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        });
        Self {
            mode,
            run_token: Cancellation::new(),
            sample,
            sent: Arc::default(),
            prepares: 0,
            commits: 0,
            entered: vec![],
            journal,
        }
    }
    async fn drive(&mut self) -> Report {
        let token = self.run_token.clone();
        run(self, Limits { turns: 2, tools: 6 }, token).await
    }
    fn counts(&self) -> (usize, usize, usize) {
        (
            self.prepares,
            self.sent.load(Ordering::SeqCst),
            self.commits,
        )
    }
}
#[async_trait]
impl Host for Client {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        self.prepares += 1;
        let model = Catalog::builtin()
            .unwrap()
            .models()
            .find(|m| m.capabilities().stream && m.capabilities().tool_use)
            .unwrap()
            .clone();
        let mut options =
            CallOptions::with_adapter(Transport(self.mode.clone(), self.sent.clone()));
        options.cancellation = self.sample.clone();
        Ok(Sample {
            model,
            context: self.journal.clone(),
            options,
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.commits += 1;
        if matches!(self.mode, Scenario::CommitFails) {
            self.run_token.cancel();
            self.sample.cancel();
            tokio::task::yield_now().await;
            return Err(Failure::Storage);
        }
        self.journal
            .messages
            .push(Message::Assistant(Box::new(reply.clone())));
        Ok(())
    }
    async fn execute(
        &mut self,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<Control, Failure> {
        self.entered.push(call.id.clone());
        if call.id == "op0" {
            self.sample.cancel();
            tokio::task::yield_now().await;
        }
        assert!(!cancel.is_cancelled());
        if matches!(self.mode, Scenario::Unresolved) && call.id == "op1" {
            self.run_token.cancel();
            cancel.cancelled().await;
            tokio::task::yield_now().await;
            return Err(Failure::Unresolved);
        }
        let failed = call.id == "op0";
        self.journal.messages.push(Message::Tool {
            id: call.id.clone(),
            failed,
            content: if failed { "refused" } else { "ok" }.into(),
        });
        Ok(Control::Continue)
    }
}

#[tokio::test]
async fn cancelling_one_run_does_not_abort_another_inflight_shared_sample() {
    let sample = Cancellation::new();
    let (a, b) = (Arc::new(Gate::default()), Arc::new(Gate::default()));
    let mut first = Client::new(Scenario::Paused(a.clone()), sample.clone());
    let mut second = Client::new(Scenario::Paused(b.clone()), sample.clone());
    let stop = first.run_token.clone();
    timeout(Duration::from_secs(5), async {
        let (one, two) = tokio::join!(
            async {
                let result = first.drive().await;
                b.release.notify_one();
                result
            },
            async {
                let (result, ()) = tokio::join!(second.drive(), async {
                    a.started.notified().await;
                    b.started.notified().await;
                    stop.cancel();
                });
                result
            }
        );
        assert_eq!(
            one,
            Report {
                turns: 1,
                tools: 0,
                exit: Exit::Failed(Failure::Cancelled)
            }
        );
        assert_eq!(
            two,
            Report {
                turns: 1,
                tools: 0,
                exit: Exit::Complete
            }
        );
    })
    .await
    .unwrap();
    assert!(!sample.is_cancelled());
    assert_eq!(first.counts(), (1, 1, 0));
    assert_eq!(second.counts(), (1, 1, 1));
}

#[tokio::test]
async fn both_cancellations_during_commit_preserve_storage_failure() {
    let mut client = Client::new(Scenario::CommitFails, Cancellation::new());
    assert_eq!(
        client.drive().await,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Failed(Failure::Storage)
        }
    );
    assert_eq!(client.counts(), (1, 1, 1));
    assert!(client.entered.is_empty());
    assert_eq!(client.journal.messages.len(), 1);
}

#[tokio::test]
async fn cancelled_second_tool_preserves_refusal_and_unknown_outcome_and_blocks_third() {
    let mut client = Client::new(Scenario::Unresolved, Cancellation::new());
    let report = timeout(Duration::from_secs(5), client.drive())
        .await
        .unwrap();
    assert_eq!(
        report,
        Report {
            turns: 1,
            tools: 2,
            exit: Exit::Failed(Failure::Unresolved)
        }
    );
    assert_eq!(client.counts(), (1, 1, 1));
    assert_eq!(client.entered, ["op0", "op1"]);
    assert!(matches!(client.journal.messages.as_slice(),
        [Message::User(_),Message::Assistant(batch),Message::Tool { id,failed:true,.. }]
        if batch.calls.len()==3 && id=="op0"));
}

#[tokio::test]
async fn reused_cancelled_sample_finishes_current_batch_then_rejects_next_request() {
    let mut client = Client::new(Scenario::Reuse, Cancellation::new());
    assert_eq!(
        client.drive().await,
        Report {
            turns: 1,
            tools: 3,
            exit: Exit::Failed(Failure::Cancelled)
        }
    );
    assert_eq!(client.counts(), (2, 1, 1));
    assert_eq!(client.entered, ["op0", "op1", "op2"]);
    assert_eq!(client.journal.messages.len(), 5);
    assert!(!client.run_token.is_cancelled());
}

#[tokio::test]
async fn cancelled_second_tool_reports_unknown_before_ending_the_run() {
    use loushang::agent::{EntryPoint, Phase, observe};
    let mut client = Client::new(Scenario::Unresolved, Cancellation::new());
    let token = client.run_token.clone();
    let (task, mut reader) = observe(&mut client, Limits::default(), token, EntryPoint::Run);
    let report = timeout(Duration::from_secs(5), task).await.unwrap();
    assert_eq!(report.exit, Exit::Failed(Failure::Unresolved));
    let mut phases = Vec::new();
    while let Some(event) = reader.next().await {
        phases.push((event.tools, event.phase));
    }
    assert!(phases.ends_with(&[
        (1, Phase::ToolDispatched),
        (1, Phase::ToolReturned(Ok(Control::Continue))),
        (2, Phase::ToolDispatched),
        (2, Phase::ToolReturned(Err(Failure::Unresolved))),
        (2, Phase::Finished(report.exit)),
    ]));
    assert_eq!(client.entered, ["op0", "op1"]);
}
