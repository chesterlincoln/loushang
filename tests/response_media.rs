use loushang::ai::*;
use serde_json::Value;

struct Emit(Part);
#[async_trait::async_trait]
impl Adapter for Emit {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(self.0.clone()).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
fn model(image: bool) -> Model {
    let mut lab = include_str!("../data/lab.json").to_owned();
    if image {
        lab = lab.replace("\"output\": [\"text\"]", "\"output\": [\"image\"]");
    }
    Catalog::from_json(&lab)
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}
fn image(mime: &str, bytes: Vec<u8>) -> Part {
    Part::Image(Content::Image {
        media_type: mime.into(),
        bytes,
    })
}
async fn rejected(m: &Model, part: Part) {
    let mut r = stream(
        m,
        Context::user("make"),
        CallOptions::with_adapter(Emit(part)),
    )
    .await
    .unwrap();
    let exposed = r.next().await.is_some();
    let error = r.finish().await.err();
    assert_eq!((exposed, error), (false, Some(CallError::Protocol)));
}
#[tokio::test]
async fn unsupported_image_is_never_published() {
    rejected(&model(false), image("image/png", vec![42])).await;
}
#[tokio::test]
async fn unsupported_text_is_never_published() {
    rejected(&model(true), Part::Text("private".into())).await;
}
#[tokio::test]
async fn mislabeled_image_is_rejected_before_exposure() {
    rejected(&model(true), image("text/plain", vec![1])).await;
}
#[tokio::test]
async fn no_successful_empty_image() {
    rejected(&model(true), image("image/png", vec![])).await;
}

#[tokio::test]
async fn reject_malformed_media_and_non_images() {
    let m = model(true);
    for name in [
        "image/",
        "image/jpeg;charset=z",
        "image/gif\r\n",
        "image/X/PNG",
        "data:image/png",
        "image/ñ",
    ] {
        rejected(&m, image(name, vec![1])).await;
    }
    rejected(&m, Part::Image(Content::Text("bad".into()))).await;
    rejected(
        &m,
        Part::Image(Content::Attachment {
            media_type: "image/png".into(),
            bytes: vec![1],
        }),
    )
    .await;
}
#[tokio::test]
async fn accepted_bytes_are_not_changed_and_are_bounded() {
    let m = model(true);
    let exact = 1024 * 1024 - "Image/PnG".len();
    let raw = image("Image/PnG", vec![23; exact]);
    let Part::Image(expected) = raw.clone() else {
        unreachable!()
    };
    let mut r = stream(
        &m,
        Context::user("hi"),
        CallOptions::with_adapter(Emit(raw)),
    )
    .await
    .unwrap();
    assert_eq!(r.next().await, Some(Event::Image(expected.clone())));
    assert_eq!(r.finish().await.unwrap().images, [expected]);
    let mut r = stream(
        &m,
        Context::user("hi"),
        CallOptions::with_adapter(Emit(image("Image/PnG", vec![1; exact + 1]))),
    )
    .await
    .unwrap();
    assert!(r.next().await.is_none());
    assert_eq!(r.finish().await, Err(CallError::Limit));
}

struct Partial;
#[async_trait::async_trait]
impl Adapter for Partial {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text(String::new())).await?;
        out.emit(image("image/jpeg", vec![1])).await?;
        let _ = out.emit(image("image/png", vec![])).await;
        Err(CallError::Unavailable)
    }
}
#[tokio::test]
async fn do_not_promote_a_good_preview_or_retry_after_invalid_output() {
    let mut opts = CallOptions::with_adapter(Partial);
    opts.max_attempts = 3;
    let mut r = stream(&model(true), Context::user("hi"), opts)
        .await
        .unwrap();
    assert!(matches!(r.next().await, Some(Event::Image(_))));
    assert!(r.next().await.is_none());
    assert_eq!(r.finish().await, Err(CallError::Protocol));
}

#[derive(Default)]
struct IgnoreFailure(std::sync::atomic::AtomicUsize);
#[async_trait::async_trait]
impl Adapter for IgnoreFailure {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let _ = out.emit(image("text/plain", vec![1])).await;
        let _ = out.emit(image("image/png", vec![2])).await;
        Err(CallError::Unavailable)
    }
}
#[tokio::test]
async fn ignoring_a_rejected_first_image_neither_publishes_nor_retries() {
    let adapter = std::sync::Arc::new(IgnoreFailure::default());
    let opts = CallOptions {
        adapter: Some(adapter.clone()),
        max_attempts: 3,
        ..Default::default()
    };
    let mut r = stream(&model(true), Context::user("draw"), opts)
        .await
        .unwrap();
    let view = r.monitor();
    assert_eq!(r.next().await, None);
    assert_eq!(r.finish().await, Err(CallError::Protocol));
    assert_eq!(adapter.0.load(std::sync::atomic::Ordering::Relaxed), 1);
    assert_eq!(
        view.snapshot().stage,
        Stage::Finished(Err(CallError::Protocol))
    );
}

struct Repeated {
    count: usize,
    part: Part,
    sends: std::sync::atomic::AtomicUsize,
}
#[async_trait::async_trait]
impl Adapter for Repeated {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.sends
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        for _ in 0..self.count {
            out.emit(self.part.clone()).await?;
        }
        Err(CallError::Unavailable)
    }
}
#[tokio::test]
async fn hidden_heartbeat_counts_for_retry_and_the_block_budget() {
    for (count, expected) in [
        (1, CallError::Unavailable),
        (65536, CallError::Unavailable),
        (65537, CallError::Limit),
    ] {
        let adapter = std::sync::Arc::new(Repeated {
            count,
            part: Part::Text(String::new()),
            sends: Default::default(),
        });
        let opts = CallOptions {
            adapter: Some(adapter.clone()),
            max_attempts: 3,
            ..Default::default()
        };
        let mut r = stream(&model(true), Context::user("test"), opts)
            .await
            .unwrap();
        assert_eq!(r.next().await, None);
        assert_eq!(r.finish().await, Err(expected));
        assert_eq!(adapter.sends.load(std::sync::atomic::Ordering::Relaxed), 1);
    }
}
#[tokio::test]
async fn the_ninth_full_image_cannot_exceed_the_cumulative_limit() {
    let adapter = Repeated {
        count: 9,
        part: image("image/png", vec![0; 1024 * 1024 - 9]),
        sends: Default::default(),
    };
    let mut r = stream(
        &model(true),
        Context::user("test"),
        CallOptions::with_adapter(adapter),
    )
    .await
    .unwrap();
    for _ in 0..8 {
        assert!(matches!(r.next().await, Some(Event::Image(_))));
    }
    assert_eq!(r.next().await, None);
    assert_eq!(r.finish().await, Err(CallError::Limit));
}
