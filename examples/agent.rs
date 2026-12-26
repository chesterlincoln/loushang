//! Offline consumer: return a local opening time to a two-turn assistant.
use loushang::{
    agent::{self, Control, Failure, Sample},
    ai::*,
};
use serde_json::{Value, json};

struct Desk {
    history: Context,
}
#[async_trait::async_trait]
impl agent::Host for Desk {
    async fn prepare(&mut self, _turn: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .map_err(|_| Failure::Policy)?
            .resolve("deepseek:deepseek-v4-pro")
            .map_err(|_| Failure::Policy)?
            .clone();
        Ok(Sample {
            model,
            context: self.history.clone(),
            options: CallOptions::with_adapter(Offline),
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.history.messages.push(reply.clone().into());
        if !reply.text.is_empty() {
            println!("{}", reply.text);
        }
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        if call.name != "hours" {
            return Err(Failure::Policy);
        }
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: "09:00".into(),
            failed: false,
        });
        Ok(Control::Continue)
    }
}

#[tokio::main]
async fn main() {
    let mut history = Context::user("图书馆几点开门？");
    history.tools.push(Tool {
        name: "hours".into(),
        description: "查询开门时间".into(),
        parameters: json!({"type":"object","additionalProperties":false}),
    });
    let mut desk = Desk { history };
    let report = agent::run(&mut desk, agent::Limits::default(), Cancellation::new()).await;
    assert_eq!(
        report,
        agent::Report {
            turns: 2,
            tools: 1,
            exit: agent::Exit::Complete
        }
    );
    assert!(
        matches!(desk.history.messages.last(),Some(Message::Assistant(r)) if r.text=="图书馆 09:00 开门。")
    );
    println!("{report:?}");
}

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(match r.context.messages.last() {
            Some(Message::Tool { content, .. }) => json!(content),
            _ => Value::Null,
        })
    }
    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(time) = prepared.as_str() {
            out.emit(Part::Text(format!("图书馆 {time} 开门。")))
                .await?;
            out.emit(Part::End(Stop::Complete)).await
        } else {
            out.emit(Part::ToolStart {
                index: 0,
                id: "open".into(),
                name: "hours".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            out.emit(Part::End(Stop::ToolUse)).await
        }
    }
}
