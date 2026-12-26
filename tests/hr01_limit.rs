use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

#[derive(Clone)]
struct Fake {
    count: usize,
    prepared: Arc<AtomicUsize>,
    sends: Arc<AtomicUsize>,
}

#[async_trait::async_trait]
impl Adapter for Fake {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.prepared.fetch_add(1, SeqCst);
        Ok(json!(matches!(
            r.context.messages.last(),
            Some(Message::Tool { .. })
        )))
    }
    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, SeqCst);
        if body == true {
            out.emit(Part::Text("done".into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: "a".into(),
            name: "list".into(),
        })
        .await?;
        let fragment = json!({"v":vec![0;self.count]}).to_string();
        println!("numbers={} bytes={}", self.count, fragment.len());
        out.emit(Part::Arguments { index: 0, fragment }).await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

#[tokio::test]
async fn single_call_and_next_request() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    for n in [65531, 65532, 65534, 65535] {
        let a = Fake {
            count: n,
            prepared: Arc::default(),
            sends: Arc::default(),
        };
        let opts = CallOptions::with_adapter(a.clone());
        let mut ctx = Context::user("check");
        ctx.tools.push(Tool {
            name: "list".into(),
            description: "one".into(),
            parameters: json!({"type":"object"}),
        });
        let first = complete(model, ctx.clone(), opts.clone()).await;
        println!("first={:?}", first.as_ref().map(|r| r.stop));
        if n == 65535 {
            assert_eq!(first, Err(CallError::Limit));
            continue;
        }
        let reply = first.unwrap();
        assert_eq!(reply.stop, Stop::ToolUse);
        assert_eq!(reply.calls.len(), 1);
        assert_eq!(reply.calls[0].arguments["v"].as_array().unwrap().len(), n);
        ctx.messages.push(reply.into());
        ctx.messages.push(Message::Tool {
            id: "a".into(),
            content: "ok".into(),
            failed: false,
        });
        let second = complete(model, ctx, opts).await.map(|r| r.stop);
        let calls = (a.prepared.load(SeqCst), a.sends.load(SeqCst));
        println!("next={second:?} total_prepare_send={calls:?}");
        if n == 65531 {
            assert_eq!(second, Ok(Stop::Complete));
            assert_eq!(calls, (2, 2));
        } else {
            assert_eq!(second, Err(CallError::Limit));
            assert_eq!(calls, (1, 1));
        }
    }
}
