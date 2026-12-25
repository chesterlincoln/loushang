//! Offline embedded product with one authorized read and a persisted model reply.
use loushang::{
    agent::Failure,
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Message, Output, Part,
        Request as Input, Stop, Tool, ToolCall,
    },
    harness::{Binding, Entry, Session, governance::*},
};
use serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, time::Duration};

struct Desk;
#[async_trait::async_trait]
impl Product for Desk {
    fn instructions(&self) -> String {
        "Use hours".into()
    }
    fn revision(&self) -> String {
        "library.v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "hours".into(),
            description: "Opening time".into(),
            parameters: json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "09:00".into(),
            failed: false,
        })
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}
struct Screen;
#[async_trait::async_trait]
impl Interaction for Screen {
    fn committed(&mut self, e: &Entry) {
        println!("记录 #{}", e.sequence)
    }
    fn text(&mut self, text: &str) {
        println!("{text}")
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let model = Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let mut log = Session::open(
        dir.path(),
        Binding {
            session: "demo".into(),
            workspace: "library".into(),
            product: "desk".into(),
            model: model.id().to_string(),
        },
    )?;
    let mut turn = Turn::new(model);
    turn.options = CallOptions::with_adapter(Offline);
    let mut run = Run {
        session: &mut log,
        product: &mut Desk,
        ui: &mut Screen,
        approval_timeout: Duration::from_secs(60),
    };
    if let Start::Finished(report) = run
        .start("first", "几点开门？", turn)
        .await
        .map_err(|e| format!("{e:?}"))?
    {
        println!("{report:?}")
    }
    Ok(())
}
struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, r: Input<'_>) -> Result<Value, CallError> {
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
