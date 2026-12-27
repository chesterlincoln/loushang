use loushang::{
    agent::{Failure, Sample},
    ai::*,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub(super) fn stream_mode() -> Option<bool> {
    match std::env::var("SCAN_MODE").as_deref() {
        Ok("plain") => Some(false),
        Ok("stream") | Err(std::env::VarError::NotPresent) => Some(true),
        _ => None,
    }
}

pub(super) fn prepare(
    history: Context,
    sent: Arc<AtomicUsize>,
    stream: bool,
) -> Result<Sample, Failure> {
    let mut config: Value =
        serde_json::from_str(include_str!("../../data/lab.json")).map_err(|_| Failure::Policy)?;
    let flag = config
        .pointer_mut("/bindings/0/capabilities/stream")
        .ok_or(Failure::Policy)?;
    *flag = Value::Bool(stream);
    let fixture = config.to_string();
    let model = CatalogLayers {
        user: &[&fixture],
        project: &[],
    }
    .build()
    .map_err(|_| Failure::Policy)?
    .resolve("lab/writer")
    .map_err(|_| Failure::Policy)?
    .clone();
    if model.capabilities().stream != stream {
        return Err(Failure::Policy);
    }
    Ok(Sample {
        model,
        context: history,
        options: CallOptions::with_adapter(Scanner(sent)),
    })
}

struct Scanner(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl Adapter for Scanner {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        assert!(matches!(&request.context.messages[..],[Message::User(t)] if t=="count"));
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        out.emit(Part::ToolStart {
            index: 0,
            id: "slot".into(),
            name: "scan".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: json!({}).to_string(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
