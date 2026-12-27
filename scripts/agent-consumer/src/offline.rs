use loushang::{
    agent::{Failure, Sample},
    ai::*,
};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Clone, Copy)]
pub enum Mode {
    Open,
    Revoked,
    RejectCommit,
}

pub struct Probe {
    pub order: Vec<&'static str>,
    mode: Mode,
    sends: Arc<AtomicUsize>,
}

impl Probe {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            order: vec![],
            sends: Arc::default(),
        }
    }
    pub fn sent(&self) -> usize {
        self.sends.load(Ordering::Relaxed)
    }
    pub fn released(&self) -> bool {
        Arc::strong_count(&self.sends) == 1
    }

    pub(super) fn sample(&mut self, mut context: Context) -> Result<Sample, Failure> {
        let model = CatalogLayers {
            user: &[include_str!("../../data/lab.json")],
            project: &[],
        }
        .build()
        .and_then(|c| c.resolve("lab/writer").cloned())
        .map_err(|_| Failure::Policy)?;
        context.tools = vec![Tool {
            name: "stock".into(),
            description: "只读库存".into(),
            parameters: json!({"type":"object","additionalProperties":false}),
        }];
        Ok(Sample {
            model,
            context,
            options: CallOptions::with_adapter(Offline(self.sends.clone())),
        })
    }

    pub(super) fn admit(&mut self) -> Result<(), Failure> {
        self.order.push("准入");
        self.check_authority()
    }

    fn check_authority(&self) -> Result<(), Failure> {
        if matches!(self.mode, Mode::Revoked) {
            return Err(Failure::Policy);
        }
        Ok(())
    }

    pub(super) fn before_store(&mut self) -> Result<(), Failure> {
        self.order.push("提交");
        if matches!(self.mode, Mode::RejectCommit) {
            return Err(Failure::Storage);
        }
        Ok(())
    }

    pub(super) fn read_stock(
        &mut self,
        query: &Reply,
        call: &ToolCall,
        cancel: &Cancellation,
    ) -> Result<u16, Failure> {
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        self.check_authority()?;
        if query.calls.as_slice() != std::slice::from_ref(call)
            || call.name != "stock"
            || call.arguments != json!({})
        {
            return Err(Failure::Policy);
        }
        Ok(7)
    }
}

struct Offline(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        match r.context.messages.as_slice() {
            [Message::User(x)] if x == "确认值班" => Ok(json!("在岗")),
            [Message::User(x)] if x == "查库存" => Ok(Value::Null),
            [
                Message::User(x),
                Message::Assistant(query),
                Message::Tool {
                    id,
                    content,
                    failed: false,
                },
            ] if x == "查库存"
                && matches!(query.calls.as_slice(), [c] if &c.id == id && c.name == "stock") =>
            {
                Ok(json!(format!("现有{content}件")))
            }
            _ => Err(CallError::InvalidInput),
        }
    }

    async fn send(&self, value: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::Relaxed);
        if let Some(text) = value.as_str() {
            out.emit(Part::Text(text.into())).await?;
            out.emit(Part::End(Stop::Complete)).await
        } else {
            out.emit(Part::ToolStart {
                index: 0,
                id: "count".into(),
                name: "stock".into(),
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
