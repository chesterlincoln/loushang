//! Public calls use the real encoder. Only delivery is replaced.
use loushang::ai::*;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

const MESSAGES: &str = "anthropic-messages";
const PROTOCOLS: [&str; 3] = ["openai-completions", "openai-responses", MESSAGES];
const REPORT: &str = r#"{"passed":false}"#;

fn binding(protocol: &str, supported: bool) -> Model {
    let mut source: Value = serde_json::from_str(include_str!("../data/lab.json")).unwrap();
    let route = &mut source["bindings"][0];
    route["baseUrl"] = json!("https://inference.example.org");
    route["protocol"] = json!(protocol);
    route["capabilities"]["structuredOutput"] = json!(supported);
    Catalog::from_json(&source.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

fn schema() -> Value {
    json!({
        "type": "object", "required":["passed"], "additionalProperties":false,
        "properties":{"passed":{"type":"boolean"}}
    })
}

#[derive(Default)]
struct Counts {
    prepares: AtomicUsize,
    records: AtomicUsize,
    sends: AtomicUsize,
}

impl Counts {
    fn check(&self, expected: [usize; 3]) {
        assert_eq!(
            [
                self.prepares.load(SeqCst),
                self.records.load(SeqCst),
                self.sends.load(SeqCst)
            ],
            expected
        );
    }
}

#[async_trait::async_trait]
impl Recorder for Counts {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        self.records.fetch_add(1, SeqCst);
        Ok(())
    }
}

struct Local {
    http: HttpAdapter,
    counts: Arc<Counts>,
    text: &'static str,
    stop: Stop,
}

#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        self.counts.prepares.fetch_add(1, SeqCst);
        self.http.prepare(request)
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        self.counts.sends.fetch_add(1, SeqCst);
        out.emit(Part::Text(self.text.into())).await?;
        out.emit(Part::End(self.stop)).await
    }
}

fn local(model: &Model, text: &'static str, stop: Stop) -> (CallOptions, Arc<Counts>) {
    let counts = Arc::new(Counts::default());
    let mut options = CallOptions::with_adapter(Local {
        http: HttpAdapter::api_key(model, "offline").unwrap(),
        counts: counts.clone(),
        text,
        stop,
    });
    options.recorder = Some(counts.clone());
    (options, counts)
}

#[tokio::test]
async fn compare_text_and_report_for_the_same_binding() {
    for protocol in PROTOCOLS {
        let model = binding(protocol, true);
        for structured in [false, true] {
            let (options, counts) = local(&model, REPORT, Stop::Complete);
            let prompt = Context::user("verify");
            let reply = if structured {
                let report = complete_structured(&model, prompt, schema(), options)
                    .await
                    .unwrap();
                assert_eq!(report.value, json!({"passed":false}));
                report.reply
            } else {
                complete(&model, prompt, options).await.unwrap()
            };
            assert_eq!(reply.origin(), (model.id(), model.protocol()));
            assert_eq!(reply.text, REPORT);
            assert_eq!(reply.stop, Stop::Complete);
            counts.check([1, 1, 1]);
        }
    }
}

#[tokio::test]
async fn truncated_or_untrustworthy_is_not_a_verdict() {
    for protocol in PROTOCOLS {
        let model = binding(protocol, true);
        for (text, stop, expected) in [
            (REPORT, Stop::Length, CallError::Truncated),
            ("{}", Stop::Complete, CallError::InvalidOutput),
            (
                r#"{"passed":"false"}"#,
                Stop::Complete,
                CallError::InvalidOutput,
            ),
            (
                r#"{"passed":false,"passed":true}"#,
                Stop::Complete,
                CallError::InvalidOutput,
            ),
        ] {
            let (opts, counts) = local(&model, text, stop);
            let result = complete_structured(&model, Context::user("verify"), schema(), opts).await;
            assert_eq!(result.err(), Some(expected));
            counts.check([1, 1, 1]);
        }
    }
}

#[tokio::test]
async fn disabled_binding_or_invalid_schema_stops_before_preparation() {
    for (supported, constraint, expected) in [
        (false, schema(), CallError::Unsupported),
        (true, json!({"type":"invalid"}), CallError::InvalidInput),
    ] {
        let model = binding(MESSAGES, supported);
        let (opts, counts) = local(&model, REPORT, Stop::Complete);
        let result = complete_structured(&model, Context::user("verify"), constraint, opts).await;
        assert_eq!(result.err(), Some(expected));
        counts.check([0, 0, 0]);
    }
}

#[tokio::test]
async fn builtin_messages_never_enter_the_adapter_or_recorder() {
    let catalog = Catalog::builtin().unwrap();
    let mut count = 0;
    for model in catalog
        .models()
        .filter(|m| m.protocol() == Protocol::AnthropicMessages)
    {
        let (opts, counts) = local(model, REPORT, Stop::Complete);
        let result = complete_structured(model, Context::user("verify"), schema(), opts).await;
        assert_eq!(result.err(), Some(CallError::Unsupported));
        counts.check([0, 0, 0]);
        count += 1;
    }
    assert_eq!(count, 10);
}
