//! Offline product, recorder and adapter for the embedding program.
use async_trait::async_trait;
use loushang::{
    agent::Failure,
    ai::{self, CallError, Cancellation, Tool, ToolCall},
    apphost::{Client, Error, Phase, View},
    harness::{
        Binding,
        governance::{Outcome, Product, Request, Turn},
    },
};
use serde_json::Value;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

#[derive(Default)]
pub struct Counts {
    product: AtomicUsize,
    prepared: AtomicUsize,
    recorded: AtomicUsize,
    sent: AtomicUsize,
}
impl Counts {
    pub fn read(&self) -> [usize; 4] {
        [&self.product, &self.prepared, &self.recorded, &self.sent].map(|v| v.load(SeqCst))
    }
}

pub struct Desk(pub Arc<Counts>);

#[async_trait]
impl Product for Desk {
    fn instructions(&self) -> String {
        self.0.product.fetch_add(1, SeqCst);
        "Respond briefly".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![]
    }
    fn revision(&self) -> String {
        "desk-v1".into()
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "unsupported".into(),
            failed: true,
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

#[async_trait]
impl ai::Recorder for Counts {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        self.recorded.fetch_add(1, SeqCst);
        Ok(())
    }
}

#[async_trait]
impl ai::Adapter for Counts {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, CallError> {
        self.prepared.fetch_add(1, SeqCst);
        Ok(serde_json::json!({}))
    }
    async fn send(&self, _: &Value, output: &ai::Output) -> Result<(), CallError> {
        self.sent.fetch_add(1, SeqCst);
        output.emit(ai::Part::Text("done".into())).await?;
        output.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

pub fn setup(fixed: bool) -> Result<(Binding, Turn, Arc<Counts>), ai::CatalogError> {
    let model = ai::Catalog::builtin()?
        .resolve("deepseek/deepseek-v4-pro")?
        .clone();
    let binding = Binding {
        session: "isolated".into(),
        product: "desk".into(),
        workspace: "temporary".into(),
        model: model.id().to_string(),
    };
    let counts = Arc::new(Counts::default());
    let mut turn = Turn::new(model);
    turn.options.adapter = Some(counts.clone());
    if fixed {
        turn.options.recorder = Some(counts.clone());
    }
    Ok((binding, turn, counts))
}

/// Only for the bounded, no-tool fixture on a dedicated runtime.
pub async fn settled(client: &Client) -> Result<View, Error> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let view = client.view(0)?;
            if !matches!(view.phase, Phase::Running | Phase::Stopping) {
                return Ok(view);
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

/// The fixture knows the original private root and expects no ancestors.
/// None means unknown. A visible Begin is not permission to execute.
pub fn receipt(
    snapshot: &loushang::harness::SessionSnapshot,
    binding: &Binding,
    op: &str,
    text: &str,
) -> Result<Option<u64>, loushang::harness::Error> {
    use loushang::harness::{Action, Error as Store};
    if snapshot.binding() != binding || !snapshot.ancestry().is_empty() {
        return Err(Store::Binding);
    }
    let Some(entry) = snapshot.find(&format!("user/{op}")) else {
        return Ok(None);
    };
    match &entry.action {
        Action::Begin { prompt } if prompt == text => Ok(Some(entry.sequence)),
        _ => Err(Store::Conflict),
    }
}
