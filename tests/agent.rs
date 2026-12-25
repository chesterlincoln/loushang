use loushang::{agent::*, ai::*};
use serde_json::{Value, json};

#[derive(Default)]
struct Store {
    messages: Vec<Message>,
    attempts: Vec<String>,
    down: bool,
    uncertain: bool,
    batch: u32,
}
struct Fixture;
#[async_trait::async_trait]
impl Adapter for Fixture {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let denied = r
            .context
            .messages
            .iter()
            .filter(|m| matches!(m, Message::Tool { failed: true, .. }))
            .count();
        Ok(if denied > 0 {
            Value::Null
        } else {
            json!(r.context.system)
        })
    }
    async fn send(&self, data: &Value, out: &Output) -> Result<(), CallError> {
        if data.is_null() {
            out.emit(Part::Text("已拒绝".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let n: u32 = data.as_str().unwrap().parse().unwrap();
        for index in 0..n {
            out.emit(Part::ToolStart {
                index,
                id: format!("item{index}"),
                name: "task".into(),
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

#[async_trait::async_trait]
impl Host for Store {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let mut context = Context::user("request");
        context.system = Some(self.batch.max(1).to_string());
        context.messages.extend(self.messages.clone());
        context.tools.push(Tool {
            name: "task".into(),
            description: "perform a task".into(),
            parameters: json!({"type":"object"}),
        });
        Ok(Sample {
            model: Catalog::builtin()
                .unwrap()
                .resolve("deepseek:deepseek-v4-pro")
                .unwrap()
                .clone(),
            context,
            options: CallOptions::with_adapter(Fixture),
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        if self.down {
            return Err(Failure::Storage);
        }
        self.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        assert!(
            self.messages
                .iter()
                .any(|m| matches!(m,Message::Assistant(r) if r.calls.contains(call)))
        );
        self.attempts.push(call.id.clone());
        if self.uncertain {
            return Err(Failure::Unresolved);
        }
        self.messages.push(Message::Tool {
            id: call.id.clone(),
            content: "denied".into(),
            failed: true,
        });
        Ok(Control::Continue)
    }
}

#[tokio::test]
async fn refusal_is_visible_at_next_sampling_boundary() {
    let mut store = Store {
        batch: 2,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        Report {
            turns: 2,
            tools: 2,
            exit: Exit::Complete
        }
    );
    assert_eq!(store.attempts, ["item0", "item1"]);
    assert!(
        matches!(store.messages.last(),Some(Message::Assistant(reply)) if reply.text=="已拒绝")
    );
}
#[tokio::test]
async fn no_side_effect_before_commit_or_over_budget() {
    for (down, exit) in [
        (true, Exit::Failed(Failure::Storage)),
        (false, Exit::Budget),
    ] {
        let mut store = Store {
            down,
            batch: 2,
            ..Default::default()
        };
        let report = run(
            &mut store,
            Limits {
                turns: 3,
                tools: if down { 2 } else { 1 },
            },
            Cancellation::new(),
        )
        .await;
        assert_eq!(report.exit, exit);
        assert!(store.attempts.is_empty());
    }
}
#[tokio::test]
async fn uncertain_first_result_stops_batch_and_next_turn() {
    let mut store = Store {
        uncertain: true,
        batch: 2,
        ..Default::default()
    };
    let report = run(&mut store, Limits::default(), Cancellation::new()).await;
    assert_eq!(report.exit, Exit::Failed(Failure::Unresolved));
    assert_eq!(report.turns, 1);
    assert_eq!(store.attempts, ["item0"]);
}
