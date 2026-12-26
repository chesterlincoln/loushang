use loushang::{ai::*, harness::model_input::Projection};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Audit {
    captures: Mutex<Vec<Projection>>,
}

#[async_trait::async_trait]
impl Recorder for Audit {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        panic!("missing logical input")
    }

    async fn record_attempt(&self, r: Request<'_>, p: Prepared<'_>) -> Result<(), CallError> {
        let (id, attempt, body) = (p.call_id, p.attempt, p.body);
        let capture = Projection::capture(r, p).unwrap();
        assert_eq!((capture.call_id(), capture.attempt()), (id, attempt));
        assert!(!id.is_empty());
        assert_eq!(capture.prepared(), serde_json::to_vec(body).unwrap());
        self.captures.lock().unwrap().push(capture);
        Ok(())
    }
}

fn verify(capture: &Projection, logical: Value, prepared: Value) {
    assert_eq!(
        serde_json::from_slice::<Value>(capture.logical()).unwrap(),
        logical
    );
    let bytes = serde_json::to_vec(&prepared).unwrap();
    assert_eq!(capture.prepared(), bytes);
    let expected_logical: [u8; 32] = Sha256::digest(capture.logical()).into();
    let expected_prepared: [u8; 32] = Sha256::digest(bytes).into();
    assert_eq!(capture.logical_digest(), expected_logical);
    assert_eq!(capture.prepared_digest(), expected_prepared);
}

fn model(protocol: &str, url: &str) -> Model {
    let source = json!({"bindings":[{
        "id":"lab:west:writer", "baseUrl":url, "protocol":protocol,
        "displayName":"Writer", "upstreamId":"writer-v2", "region":"west", "lane":"review",
        "capabilities":{
            "contextWindow":8192, "input":["text","image"], "output":["text","image"],
            "stream":true, "toolUse":true, "reasoning":true, "reasoningEfforts":["none","high"],
            "structuredOutput":true, "attachment":true, "temperature":true
        },
        "defaults":{"temperature":0.25,"maxOutputTokens":300}
    }]});
    Catalog::from_json(&source.to_string())
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

const URL: &str = "https://inference.example.org/v1";
const CHAT: &str = "openai-completions";

fn expected_model(protocol: &str, url: &str) -> Value {
    json!({"id":"lab:west:writer", "protocol":protocol, "base_url":url,
        "upstream_id":"writer-v2","region":"west","lane":"review"})
}

struct Preview(HttpAdapter, Arc<Audit>);

#[async_trait::async_trait]
impl Adapter for Preview {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        self.0.prepare(r)
    }

    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        assert_eq!(
            self.1.captures.lock().unwrap()[0].prepared(),
            serde_json::to_vec(body).unwrap()
        );
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn three_http_preparations_include_defaults_and_visible_headers_only_in_prepared() {
    let messages = json!([{"role":"user","content":"校对"}]);
    for (protocol, prepared) in [
        (
            CHAT,
            json!({"body":{"model":"writer-v2","stream":false,"temperature":0.25,
            "max_tokens":300,"messages":messages},"headers":{}}),
        ),
        (
            "openai-responses",
            json!({"body":{"model":"writer-v2","stream":false,"temperature":0.25,
            "max_output_tokens":300,"input":messages,"store":false},"headers":{}}),
        ),
        (
            "anthropic-messages",
            json!({"body":{"model":"writer-v2","stream":false,"temperature":0.25,
            "max_tokens":300,"messages":[{"role":"user","content":[{"type":"text","text":"校对"}]}]},
            "headers":{"anthropic-version":"2023-06-01"}}),
        ),
    ] {
        let model = model(protocol, URL);
        let http = HttpAdapter::api_key(&model, "test-auth-only")
            .unwrap()
            .with_request_id("transport-only")
            .unwrap();
        let audit = Arc::new(Audit::default());
        let mut options = CallOptions::with_adapter(Preview(http, audit.clone()));
        options.recorder = Some(audit.clone());
        complete(&model, Context::user("校对"), options)
            .await
            .unwrap();
        let log = audit.captures.lock().unwrap();
        assert_eq!(log.len(), 1);
        verify(
            &log[0],
            json!({
                "version":1, "model":expected_model(protocol, URL), "system":null,
                "messages":[{"kind":"user","text":"校对"}],"tools":[],
                "options":{"streaming":false,"schema":null,"max_output_tokens":null,"temperature":null,
                    "reasoning":"default","tool_choice":"auto","cache_key":null,"cache_retention":null}
            }),
            prepared,
        );
    }
}

struct Local(Vec<Part>);

#[async_trait::async_trait]
impl Adapter for Local {
    fn supports_assistant_text(&self) -> bool {
        true
    }

    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let reasoning: Vec<_> = r
            .context
            .messages
            .iter()
            .filter_map(|message| match message {
                Message::Assistant(reply) => Some(&reply.reasoning),
                _ => None,
            })
            .collect();
        Ok(json!([r.model.upstream_id(),reasoning,{"schema":r.schema}]))
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for part in &self.0 {
            out.emit(part.clone()).await?;
        }
        Ok(())
    }
}

fn lookup() -> Tool {
    Tool {
        name: "lookup".into(),
        description: "查找页码".into(),
        parameters: json!({"type":"object","properties":{"pages":{"type":"array","items":{"type":"integer"}}},"required":["pages"]}),
    }
}

fn lookup_response() -> Local {
    Local(vec![
        Part::Reasoning("原绑定私有".into()),
        Part::Text("核对中".into()),
        Part::Image(Content::Image {
            media_type: "image/webp".into(),
            bytes: vec![255],
        }),
        Part::ToolStart {
            index: 0,
            id: "a".into(),
            name: "lookup".into(),
        },
        Part::Arguments {
            index: 0,
            fragment: r#"{"pages":[3,1]}"#.into(),
        },
        Part::ToolStart {
            index: 1,
            id: "b".into(),
            name: "lookup".into(),
        },
        Part::Arguments {
            index: 1,
            fragment: r#"{"pages":[2]}"#.into(),
        },
        Part::Usage(Usage {
            output: Some(37),
            ..Usage::default()
        }),
        Part::End(Stop::ToolUse),
    ])
}

#[tokio::test]
async fn structured_continuation_preserves_only_repaired_and_route_scoped_history() {
    let from = model(CHAT, URL);
    let mut context = Context::user("检查\n\"引用\" ");
    context.system = Some("仅核对".into());
    context.tools.push(lookup());
    context.messages.extend([
        Message::AssistantText("已收到".into()),
        Message::UserContent(vec![
            Content::Image {
                media_type: "image/png".into(),
                bytes: vec![251, 255],
            },
            Content::Text("对照".into()),
            Content::Attachment {
                media_type: "application/pdf".into(),
                bytes: vec![0, 1, 2],
            },
        ]),
    ]);
    let reply = complete(
        &from,
        context.clone(),
        CallOptions::with_adapter(lookup_response()),
    )
    .await
    .unwrap();
    assert_eq!(reply.reasoning, "原绑定私有");
    context.messages.extend([
        reply.into(),
        Message::Tool {
            id: "b".into(),
            content: "缺页".into(),
            failed: true,
        },
        Message::Tool {
            id: "stale".into(),
            content: "不可保留".into(),
            failed: false,
        },
        Message::Tool {
            id: "a".into(),
            content: "已核".into(),
            failed: false,
        },
    ]);
    let schema =
        json!({"type":"object","properties":{"count":{"type":"integer"}},"required":["count"]});
    for (url, reasoning) in [(URL, "原绑定私有"), ("https://other.example.org/v1", "")] {
        let audit = Arc::new(Audit::default());
        let mut options = CallOptions::with_adapter(Local(vec![
            Part::Text(r#"{"count":2}"#.into()),
            Part::End(Stop::Complete),
        ]));
        options.recorder = Some(audit.clone());
        options.pairing = Pairing::DropUnpaired;
        options.generation = Generation {
            max_output_tokens: Some(234),
            temperature: Some(0.125),
            reasoning: Reasoning::Effort("high".into()),
            tool_choice: ToolChoice::None,
            cache_key: Some("这次核对".into()),
            cache_retention: Some(CacheRetention::Long),
        };
        let result =
            complete_structured(&model(CHAT, url), context.clone(), schema.clone(), options)
                .await
                .unwrap();
        assert_eq!(result.reply.repairs, 1);
        assert_eq!(result.value, json!({"count":2}));
        let log = audit.captures.lock().unwrap();
        assert_eq!(log.len(), 1);
        verify(
            &log[0],
            json!({
                "version":1, "model":expected_model(CHAT,url),"system":"仅核对",
                "messages":[
                    {"kind":"user","text":"检查\n\"引用\" "},
                    {"kind":"assistant_text","text":"已收到"},
                    {"kind":"user_content","content":[
                        {"kind":"image","media_type":"image/png","data":"+/8="},
                        {"kind":"text","text":"对照"},
                        {"kind":"attachment","media_type":"application/pdf","data":"AAEC"}
                    ]},
                    {"kind":"assistant","text":"核对中","reasoning":reasoning,"calls":[
                        {"id":"a","name":"lookup","arguments":{"pages":[3,1]}},
                        {"id":"b","name":"lookup","arguments":{"pages":[2]}}
                    ],"images":[{"kind":"image","media_type":"image/webp","data":"/w=="}],"stop":"tool_use"},
                    {"kind":"tool","id":"b","content":"缺页","failed":true},
                    {"kind":"tool","id":"a","content":"已核","failed":false}
                ],
                "tools":[{"name":"lookup","description":"查找页码","parameters":{
                    "type":"object","properties":{"pages":{"type":"array","items":{"type":"integer"}}},"required":["pages"]
                }}],
                "options":{"streaming":false,"schema":schema,"max_output_tokens":234,"temperature":0.125,
                    "reasoning":{"effort":"high"},"tool_choice":"none","cache_key":"这次核对","cache_retention":"long"}
            }),
            json!(["writer-v2",[reasoning],{"schema":schema}]),
        );
    }
}

#[tokio::test]
async fn explicit_choices_and_stop_reasons_survive_in_order() {
    let model = model(CHAT, URL);
    let mut context = Context::user("继续");
    for stop in [Stop::Complete, Stop::Length] {
        let options =
            CallOptions::with_adapter(Local(vec![Part::Text("正文".into()), Part::End(stop)]));
        let answer = complete(&model, context.clone(), options).await.unwrap();
        context.messages.push(answer.into());
    }
    context.tools.push(lookup());
    for (reasoning, choice, expected, tool) in [
        (
            Reasoning::Enabled,
            ToolChoice::Named("lookup".into()),
            "enabled",
            json!({"named":"lookup"}),
        ),
        (
            Reasoning::Disabled,
            ToolChoice::Required,
            "disabled",
            json!("required"),
        ),
    ] {
        let audit = Arc::new(Audit::default());
        let mut options = CallOptions::with_adapter(lookup_response());
        options.recorder = Some(audit.clone());
        options.generation.reasoning = reasoning;
        options.generation.tool_choice = choice;
        options.generation.cache_retention = Some(CacheRetention::Short);
        complete(&model, context.clone(), options).await.unwrap();
        let log = audit.captures.lock().unwrap();
        let logical = serde_json::from_slice::<Value>(log[0].logical()).unwrap();
        assert_eq!(
            logical["messages"],
            json!([
                {"kind":"user","text":"继续"},
                {"kind":"assistant","text":"正文","reasoning":"","calls":[],"images":[],"stop":"complete"},
                {"kind":"assistant","text":"正文","reasoning":"","calls":[],"images":[],"stop":"length"}
            ])
        );
        assert_eq!(
            logical["options"],
            json!({
                "streaming":false,"schema":null,"max_output_tokens":null,"temperature":null,
                "reasoning":expected,"tool_choice":tool,"cache_key":null,"cache_retention":"short"
            })
        );
    }
}

struct Retry(Arc<Audit>);

#[async_trait::async_trait]
impl Adapter for Retry {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let sequence = self.0.captures.lock().unwrap().len() % 2 + 1;
        Ok(json!({"sequence":sequence,"stream":r.streaming}))
    }

    async fn send(&self, body: &Value, out: &Output) -> Result<(), CallError> {
        assert_eq!(
            self.0.captures.lock().unwrap().last().unwrap().prepared(),
            serde_json::to_vec(body).unwrap()
        );
        if body["sequence"] == 1 {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("ok".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::test]
async fn retry_keeps_both_attempts_and_separates_identity_from_content() {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    let audit = Arc::new(Audit::default());
    for _ in 0..2 {
        let mut options = CallOptions::with_adapter(Retry(audit.clone()));
        options.recorder = Some(audit.clone());
        options.max_attempts = 2;
        stream(model, Context::user("重试"), options)
            .await
            .unwrap()
            .finish()
            .await
            .unwrap();
    }
    let log = audit.captures.lock().unwrap();
    assert_eq!(log.len(), 4);
    assert_ne!(log[0].call_id(), log[2].call_id());
    for pair in log.as_chunks::<2>().0 {
        assert_eq!(pair[0].call_id(), pair[1].call_id());
        assert_ne!(pair[0].prepared_digest(), pair[1].prepared_digest());
        for (index, capture) in pair.iter().enumerate() {
            assert_eq!(capture.attempt() as usize, index + 1);
            assert_eq!(capture.logical(), log[0].logical());
            assert_eq!(capture.prepared(), log[index].prepared());
            verify(
                capture,
                json!({
                    "version":1,"model":{"id":"lab:west:writer","protocol":CHAT,"base_url":URL,
                        "upstream_id":"writer","region":null,"lane":null},
                    "system":null,"messages":[{"kind":"user","text":"重试"}],"tools":[],
                    "options":{"streaming":true,"schema":null,"max_output_tokens":null,"temperature":null,
                        "reasoning":"default","tool_choice":"auto","cache_key":null,"cache_retention":null}
                }),
                json!({"sequence":index+1,"stream":true}),
            );
        }
    }
}
