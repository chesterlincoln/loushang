//! 同批申请两本书，读者只批准其中一本。两种顺序的最后一条事实不同。
use loushang::{
    agent::{Exit, Failure, Report},
    ai::{self, CallError, Message, Part},
    harness::{Action, Binding, Entry, Session, State, governance::*},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Bound(u64, u64, u16),
    Recorded(u16),
    Declined(u64),
    Loaned(u64),
}
use Step::*;
type Steps = Arc<Mutex<Vec<Step>>>;

struct Ledger {
    steps: Steps,
    approved: &'static str,
}

impl Recording for Ledger {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn ai::Recorder>, Failure> {
        self.steps
            .lock()
            .unwrap()
            .push(Bound(site.begin, site.head, site.round));
        Ok(Arc::new(Check {
            round: site.round,
            steps: self.steps.clone(),
            approved: self.approved,
        }))
    }
}

struct Check {
    round: u16,
    steps: Steps,
    approved: &'static str,
}

#[async_trait::async_trait]
impl ai::Recorder for Check {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        let messages = &input.context.messages;
        assert_eq!(p.attempt, 1);
        assert_eq!(p.body, messages.len());
        match self.round {
            1 => assert!(matches!(messages.as_slice(), [Message::User(_)])),
            2 => {
                let [Message::User(_), Message::Assistant(reply), results @ ..] =
                    messages.as_slice()
                else {
                    return Err(CallError::Recording);
                };
                assert_eq!(reply.calls.len(), 2);
                assert_eq!(results.len(), 2);
                for (call, result) in reply.calls.iter().zip(results) {
                    let Message::Tool {
                        id,
                        content,
                        failed,
                    } = result
                    else {
                        return Err(CallError::Recording);
                    };
                    assert_eq!(id, &call.id);
                    assert_eq!(*failed, call.arguments["book"] != self.approved);
                    if !failed {
                        assert_eq!(content, &format!("已借出{}", self.approved));
                    }
                }
            }
            _ => return Err(CallError::Recording),
        }
        self.steps.lock().unwrap().push(Recorded(self.round));
        Ok(())
    }
}

struct Batch;
#[async_trait::async_trait]
impl ai::Adapter for Batch {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        Ok(json!(input.context.messages.len()))
    }

    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        if body == 4 {
            out.emit(Part::Text("已处理两项申请".into())).await?;
            return out.emit(Part::End(ai::Stop::Complete)).await;
        }
        assert_eq!(body, 1);
        for (index, book) in [(0, "昆虫记"), (1, "海底两万里")] {
            out.emit(Part::ToolStart {
                index,
                id: format!("loan-{index}"),
                name: "borrow".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: json!({"book":book}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(ai::Stop::ToolUse)).await
    }
}

#[derive(Default)]
struct Library(Vec<String>);
#[async_trait::async_trait]
impl Product for Library {
    fn instructions(&self) -> String {
        "按书名申请借阅".into()
    }
    fn revision(&self) -> String {
        "library-v3".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "borrow".into(),
            description: self.instructions(),
            parameters: json!({
                "type":"object",
                "properties":{"book":{"type":"string"}},
                "required":["book"],"additionalProperties":false
            }),
        }]
    }
    fn inspect(&self, c: &ai::ToolCall) -> Request {
        let book = c.arguments["book"].as_str().unwrap();
        Request::Approval {
            summary: book.into(),
            version: book.into(),
        }
    }
    async fn perform(
        &mut self,
        c: &ai::ToolCall,
        version: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        assert_eq!(c.arguments["book"], version);
        self.0.push(version.into());
        Ok(Outcome {
            content: format!("已借出{version}"),
            failed: false,
        })
    }
}

fn completion(entry: &Entry) -> Option<Step> {
    match &entry.action {
        Action::Result { failed: false, .. } => Some(Loaned(entry.sequence)),
        Action::Decide { approve: false, .. } => Some(Declined(entry.sequence)),
        _ => None,
    }
}

struct Reader {
    approved: &'static str,
    steps: Steps,
}
#[async_trait::async_trait]
impl Interaction for Reader {
    fn committed(&mut self, e: &Entry) {
        if let Some(step) = completion(e) {
            self.steps.lock().unwrap().push(step);
        }
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        Some(matches!(&e.action, Action::Propose { summary, .. } if summary == self.approved))
    }
}

async fn check_batch(approved: &'static str, completed: [Step; 2]) {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut session = Session::open(
        dir.path(),
        Binding {
            session: "reader".into(),
            product: "library".into(),
            workspace: "desk".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Batch);
    let steps = Steps::default();
    let mut ledger = Ledger {
        steps: steps.clone(),
        approved,
    };
    let mut library = Library::default();
    let mut run = Run {
        session: &mut session,
        product: &mut library,
        ui: &mut Reader {
            approved,
            steps: steps.clone(),
        },
        approval_timeout: Duration::from_secs(30),
    };
    let Start::Finished(report) = run
        .start_recorded("loans", "借阅昆虫记和海底两万里", turn, &mut ledger)
        .await
        .unwrap()
    else {
        panic!("首次申请被判为重放");
    };
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 2,
            exit: Exit::Complete
        }
    );
    assert_eq!(library.0, [approved]);
    assert_eq!(session.state(), &State::Idle);
    // Begin、Assistant、两次 Propose 和 Decide、一次 Result，第二轮才看到四条模型消息。
    let log = session.since(0).unwrap();
    assert_eq!(log.len(), 9);
    assert_eq!(
        log.iter().filter_map(completion).collect::<Vec<_>>(),
        completed
    );
    assert!(matches!(
        log[8].action,
        Action::Finish { success: true, .. }
    ));
    let [first, last] = completed;
    assert_eq!(
        *steps.lock().unwrap(),
        [
            Bound(1, 1, 1),
            Recorded(1),
            first,
            last,
            Bound(1, 7, 2),
            Recorded(2)
        ]
    );
}

#[tokio::test]
async fn batch_ends_with_committed_rejection() {
    check_batch("昆虫记", [Loaned(5), Declined(7)]).await;
}

#[tokio::test]
async fn batch_ends_with_committed_loan() {
    check_batch("海底两万里", [Declined(4), Loaned(7)]).await;
}
