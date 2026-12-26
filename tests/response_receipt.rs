use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Lost(Arc<AtomicUsize>);
#[async_trait::async_trait]
impl Adapter for Lost {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        out.emit(Part::ToolStart {
            index: 2,
            id: "a".into(),
            name: "read".into(),
        })
        .await?;
        Err(CallError::Unavailable)
    }
}
#[tokio::test]
async fn receiving_only_an_identity_is_enough_to_prevent_replay() {
    let catalog = Catalog::builtin().unwrap();
    let model = catalog.resolve("dashscope:qwen4-max").unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let mut opts = CallOptions::with_adapter(Lost(count.clone()));
    opts.max_attempts = 3;
    let mut ctx = Context::user("check");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "read".into(),
        parameters: json!({"type":"object"}),
    });
    let mut r = stream(model, ctx, opts).await.unwrap();
    assert!(matches!(r.next().await, Some(Event::ToolStarted { .. })));
    assert_eq!(r.finish().await, Err(CallError::Unavailable));
    assert_eq!(count.load(Ordering::SeqCst), 1);
}
