//! 只使用公开 SDK。所有目标和输入均为合成数据。
use loushang::apphost::history::{Receiver, Revoker, Source};
use loushang::{
    ai::*,
    apphost::selection::{Host, Settings},
};
use serde_json::Value;
use std::sync::{Arc, Mutex};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub const NOTE: &str = " 已修复\n保留空格 ";
pub const QUESTION: &str = "如何验收？";
pub const ADDRESS: &str = "https://blue.example.org/v1";
pub const OTHER: &str = "https://project.example.org/v1";

pub fn select(base: &str, account: &str, responses: bool) -> Result<Host> {
    let (protocol, path) = if responses {
        ("openai-responses", "/responses")
    } else {
        ("openai-completions", "/chat/completions")
    };
    let doc = serde_json::json!({"bindings":[{
        "id":"lab:west:writer","displayName":"Writer","baseUrl":base,"protocol":protocol,
        "capabilities":{"contextWindow":8192,"input":["text"],"output":["text"],
        "stream":true,"toolUse":false,"reasoning":true,"reasoningEfforts":["high"],
        "structuredOutput":false,"attachment":false,"temperature":false}
    }]})
    .to_string();
    let settings = Settings {
        models: CatalogLayers {
            user: &[&doc],
            project: &[],
        }
        .build_with_origins()?,
        user: "lab:west:writer".parse()?,
        project: None,
    };
    let http = HttpAdapter::api_key(settings.pick(None)?.0, "offline")?;
    let mut host = Host::new(settings, 65536);
    host.authorize(http, account, &format!("{base}{path}"), || true)?;
    let plan = host.preview(None, Reasoning::Effort("high".into()), QUESTION)?;
    drop(host.confirm(plan)?);
    Ok(host)
}

struct Previous;
#[async_trait::async_trait]
impl Adapter for Previous {
    fn prepare(&self, _: Request<'_>) -> std::result::Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> std::result::Result<(), CallError> {
        out.emit(Part::Reasoning("私有推理".into())).await?;
        out.emit(Part::Text(format!("草案{NOTE}未公布日期")))
            .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

pub async fn original(model: &Model) -> Result<Reply> {
    Ok(complete(
        model,
        Context::user("私有旧问题"),
        CallOptions::with_adapter(Previous),
    )
    .await?)
}

pub fn source(reply: &Reply, revision: u64) -> Source<'_> {
    let start = "草案".len();
    Source {
        entry: 7,
        revision,
        reply,
        bytes: start..start + NOTE.len(),
    }
}

#[derive(Default)]
pub struct Log {
    pub prepared: Vec<Vec<Message>>,
    pub recorded: Vec<(String, u16, Vec<Message>, Value)>,
    pub received: Vec<Value>,
    pub finished: Vec<(String, Vec<Transport>)>,
    pub revoke: Option<(At, Revoker)>,
    pub first_error: Option<CallError>,
    pub stop: Option<Stop>,
    pub pending: bool,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum At {
    Prepare,
    Record,
    Receive,
}
impl Log {
    fn leave(&self, at: At) {
        if let Some((when, token)) = &self.revoke
            && *when == at
        {
            token.revoke();
        }
    }
}

pub struct Inbox {
    model: Model,
    account: String,
    url: String,
    encoder: Box<dyn Adapter>,
    pub log: Mutex<Log>,
}

impl Inbox {
    pub fn new(choice: &loushang::apphost::selection::Choice) -> Result<Arc<Self>> {
        let model = choice.model.clone();
        let account = choice.account.clone();
        let url = choice.url.clone();
        let encoder = HttpAdapter::api_key(&model, "offline")?
            .with_authorization(&choice.account, move |m, u, a| {
                m == &model && u == url && a == account
            })?;
        Ok(Arc::new(Self {
            model: choice.model.clone(),
            account: choice.account.clone(),
            url: choice.url.clone(),
            encoder: Box::new(encoder),
            log: Mutex::default(),
        }))
    }
}

impl Receiver for Inbox {
    fn target(&self) -> (&Model, &str, &str) {
        (&self.model, &self.account, &self.url)
    }
}

#[async_trait::async_trait]
impl Adapter for Inbox {
    fn supports_assistant_text(&self) -> bool {
        true
    }
    fn prepare(&self, r: Request<'_>) -> std::result::Result<Value, CallError> {
        let mut log = self.log.lock().map_err(|_| CallError::Protocol)?;
        log.prepared.push(r.context.messages.clone());
        log.leave(At::Prepare);
        self.encoder.prepare(r)
    }
    async fn send(&self, body: &Value, out: &Output) -> std::result::Result<(), CallError> {
        let (pending, stop) = {
            let mut log = self.log.lock().map_err(|_| CallError::Protocol)?;
            log.received.push(body.clone());
            log.leave(At::Receive);
            if let Some(error) = log.first_error.take() {
                if error == CallError::Unavailable {
                    out.report_transport(Transport::HttpStatus(503));
                }
                return Err(error);
            }
            (log.pending, log.stop.unwrap_or(Stop::Complete))
        };
        if pending {
            return std::future::pending().await;
        }
        out.report_transport(Transport::HttpStatus(200));
        out.emit(Part::Text("已核对".into())).await?;
        out.emit(Part::End(stop)).await
    }
}

#[async_trait::async_trait]
impl Recorder for Inbox {
    async fn record(&self, _: Prepared<'_>) -> std::result::Result<(), CallError> {
        Err(CallError::Recording)
    }
    async fn record_attempt(
        &self,
        r: Request<'_>,
        p: Prepared<'_>,
    ) -> std::result::Result<(), CallError> {
        let mut log = self.log.lock().map_err(|_| CallError::Recording)?;
        log.recorded.push((
            p.call_id.into(),
            p.attempt,
            r.context.messages.clone(),
            p.body.clone(),
        ));
        log.leave(At::Record);
        Ok(())
    }
    fn finished_with_transport(&self, o: Outcome<'_>, facts: &[Transport]) {
        if let Ok(mut log) = self.log.lock() {
            log.finished.push((o.call_id.into(), facts.to_vec()));
        }
    }
}

pub fn verify(inbox: &Inbox, answer: &Reply) -> Result<()> {
    let log = inbox.log.lock().map_err(|_| "无法核对收件")?;
    if answer.stop != Stop::Complete
        || answer.text != "已核对"
        || log.received.len() != 1
        || log.recorded.len() != 1
    {
        return Err("请核对原调用，勿重发".into());
    }
    Ok(())
}
