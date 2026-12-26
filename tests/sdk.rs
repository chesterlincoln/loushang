use loushang::ai::*;
use serde_json::Value;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

struct Local(Arc<AtomicUsize>, bool);
#[async_trait::async_trait]
impl Adapter for Local {
    fn supports_assistant_text(&self) -> bool {
        self.1
    }
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        if r.model.source() == ModelSource::Project {
            assert!(
                matches!(&r.context.messages[..],[Message::AssistantText(s),Message::User(_)] if s=="public")
            );
        }
        Ok(match r.context.messages.first() {
            Some(Message::AssistantText(text)) => Value::String(text.clone()),
            _ => Value::Null,
        })
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        out.emit(Part::Reasoning("private".into())).await?;
        out.emit(Part::Text("public".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn changing_the_destination_requires_a_new_binding_and_explicit_history() {
    let personal =
        include_str!("../data/lab.json").replace("\"reasoning\": false", "\"reasoning\": true");
    let project = personal.replace("inference.example.org", "elsewhere.example.org");
    let user = CatalogLayers {
        user: &[&personal],
        project: &[],
    };
    let current = user.build().unwrap();
    let original = current.resolve("lab/writer").unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let offline = || CallOptions::with_adapter(Local(count.clone(), true));
    let pending = stream(original, Context::user("start"), offline())
        .await
        .unwrap();
    let next = CatalogLayers {
        project: &[&project],
        ..user
    }
    .build()
    .unwrap();
    let answer = pending.finish().await.unwrap();
    let changed = next.get(answer.origin().0).unwrap();
    assert_ne!(original, changed);
    assert_eq!(original.base_url(), "https://inference.example.org/v1");
    assert_eq!(changed.base_url(), "https://elsewhere.example.org/v1");
    assert_eq!(answer.reasoning, "private");
    let bound = HttpAdapter::api_key(original, "sample").unwrap();
    assert_eq!(
        bound.prepare(Request {
            model: changed,
            context: &Context::user("new"),
            streaming: false,
            generation: &Generation::default(),
            schema: None
        }),
        Err(CallError::Authentication)
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);
    assert!(
        CatalogLayers {
            project: &["{}"],
            ..user
        }
        .build()
        .is_err()
    );
    assert_eq!(next.get(original.id()).unwrap(), changed);
    let mut approved = Context::user("continue");
    approved
        .messages
        .insert(0, Message::AssistantText(answer.text));
    let unsupported = CallOptions::with_adapter(Local(count.clone(), false));
    assert_eq!(
        complete(changed, approved.clone(), unsupported).await,
        Err(CallError::Unsupported)
    );
    assert_eq!(count.load(Ordering::SeqCst), 1);
    complete(changed, approved, offline()).await.unwrap();
    assert_eq!(count.load(Ordering::SeqCst), 2);
    assert_eq!(user.build().unwrap().get(original.id()).unwrap(), original);
}
