//! 馆藏检索。离线适配器连续查书号和架位，每轮只允许一次尝试。
//! 仅在内存中保存准备记录，不能据此判断请求送达或实现崩溃恢复。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part, Recorder},
    harness::{Binding, Entry, Session, governance::*},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, OnceLock},
    time::Duration,
};

struct Ledger {
    session: Binding,
    approved: ai::Model,
    samples: Vec<Arc<Sample>>,
}

struct Sample {
    position: (u64, u64, u16),
    approved: ai::Model,
    attempt: OnceLock<(String, u16)>,
}

impl Recording for Ledger {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        if site.binding != &self.session
            || site.model != &self.approved
            || site.product_revision != "library-v1"
        {
            return Err(Failure::Policy);
        }
        let sample = Arc::new(Sample {
            position: (site.begin, site.head, site.round),
            approved: self.approved.clone(),
            attempt: OnceLock::new(),
        });
        self.samples.push(sample.clone());
        Ok(sample)
    }
}

#[async_trait::async_trait]
impl Recorder for Sample {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        p: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        if input.model != &self.approved
            || p.model != self.approved.id()
            || p.attempt != 1
            || p.call_id.is_empty()
            || p.body != &payload(input)?
        {
            return Err(CallError::Recording);
        }
        // 要求持久化的宿主应在此等待提交确认。
        self.attempt
            .set((p.call_id.into(), p.attempt))
            .map_err(|_| CallError::Recording)
    }
}

struct Library;
#[async_trait::async_trait]
impl Product for Library {
    fn revision(&self) -> String {
        "library-v1".into()
    }
    fn instructions(&self) -> String {
        "用书名查书号，再用书号查架位。".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "lookup".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","properties":{"key":{"type":"string"}},"required":["key"],"additionalProperties":false}),
        }]
    }
    fn inspect(&self, c: &ai::ToolCall) -> Request {
        let found = match (c.name.as_str(), c.arguments["key"].as_str()) {
            ("lookup", Some("昆虫记")) => Some("Q96"),
            ("lookup", Some("Q96")) => Some("二楼 7 号架"),
            _ => None,
        };
        Request::Observed(Outcome {
            content: found.unwrap_or("无记录").into(),
            failed: found.is_none(),
        })
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}

// 该本地协议只接受本次检索所需的最后一条输入。
fn payload(input: ai::Request<'_>) -> Result<Value, CallError> {
    let key = match input.context.messages.last() {
        Some(Message::User(title)) => title,
        Some(Message::Tool {
            content,
            failed: false,
            ..
        }) => content,
        _ => return Err(CallError::InvalidInput),
    };
    Ok(json!({"key":key}))
}

struct Local;
#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        payload(input)
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        let key = body["key"].as_str().ok_or(CallError::InvalidInput)?;
        let id = match key {
            "昆虫记" => "title",
            "Q96" => "shelf",
            location => {
                out.emit(Part::Text(location.into())).await?;
                return out.emit(Part::End(ai::Stop::Complete)).await;
            }
        };
        out.emit(Part::ToolStart {
            index: 0,
            id: id.into(),
            name: "lookup".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: body.to_string(),
        })
        .await?;
        out.emit(Part::End(ai::Stop::ToolUse)).await
    }
}

struct Reader;
#[async_trait::async_trait]
impl Interaction for Reader {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, text: &str) {
        print!("{text}")
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "demo".into(),
        product: "library".into(),
        workspace: "reading".into(),
        model: model.id().to_string(),
    };
    let mut session = Session::open(dir.path(), binding.clone())?;
    let mut ledger = Ledger {
        session: binding,
        approved: model.clone(),
        samples: vec![],
    };
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Local);
    turn.options.max_attempts = 1;
    let mut run = Run {
        session: &mut session,
        product: &mut Library,
        ui: &mut Reader,
        approval_timeout: Duration::from_secs(30),
    };
    match run
        .start_recorded("find", "昆虫记", turn, &mut ledger)
        .await
        .map_err(|e| format!("{e:?}"))?
    {
        Start::Finished(report) if report.exit == Exit::Complete => {
            let prepared: Vec<_> = ledger
                .samples
                .iter()
                .filter(|s| s.attempt.get().is_some())
                .map(|s| s.position)
                .collect();
            if prepared != [(1, 1, 1), (1, 3, 2), (1, 5, 3)] {
                return Err("准备记录与检索过程不符".into());
            }
            println!("，共准备 {} 次请求", prepared.len());
        }
        Start::Finished(report) => return Err(format!("检索中止 {:?}", report.exit).into()),
        Start::Replayed(_) => println!("已受理，无需再次检索"),
    }
    Ok(())
}
