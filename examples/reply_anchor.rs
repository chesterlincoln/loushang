//! 单个受信宿主，两个独立会话，各允许一次标题生成。只读重开时不发起新请求。
//! 临时目录和内存交接仅用于离线演示。生产宿主须独占写入、核权并独立持久保存
//! 原来源、请求、绑定及逐次记录。找到本地回复不能证明远端送达或持久化。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part, Recorder},
    harness::{Action, Binding, Entry, ReplyAnchor, Session, governance::*},
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

type DemoResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

#[tokio::main(flavor = "current_thread")]
async fn main() -> DemoResult {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    write_title(&model, "search", "新增按作者搜索", Some("按作者查找图书")).await?;
    write_title(&model, "export", "新增导出书单", None).await
}

async fn write_title(
    model: &ai::Model,
    op: &'static str,
    change: &'static str,
    reply: Option<&'static str>,
) -> DemoResult {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let order = Arc::new(Order {
        binding: Binding {
            session: format!("release-{op}"),
            product: "headline".into(),
            workspace: "library".into(),
            model: model.id().to_string(),
        },
        op,
        model: model.clone(),
        change,
        attempt: OnceLock::new(),
    });
    let sends = Arc::new(AtomicUsize::new(0));
    let mut turn = Turn::new(model.clone());
    turn.options = ai::CallOptions::with_adapter(Offline {
        reply,
        sends: sends.clone(),
    });
    turn.options.max_attempts = 1;
    let mut session = Session::open(dir.path(), order.binding.clone())?;
    let result = Run {
        session: &mut session,
        product: &mut Headline,
        ui: &mut Silent,
        approval_timeout: Duration::from_secs(5),
    }
    .start_recorded(order.op, order.change, turn, &mut Host(order.clone()))
    .await;
    drop(session);

    // 即使会话重新就绪，也只核查原会话与本次准备时留下的关联。
    let snapshot = Session::inspect(dir.path(), &order.binding)?.ok_or("原会话缺失，暂停核查")?;
    let found = order
        .load_anchor()?
        .locate(&snapshot)
        .map_err(|_| "会话记录不一致，暂停核查")?;
    if sends.load(Ordering::Relaxed) != 1 {
        return Err("离线发送次数异常，暂停核查".into());
    }
    let Ok(Start::Finished(report)) = result else {
        return Err("受理或收尾待核实，不重发".into());
    };
    show_outcome(op, report.exit, found, reply)
}

fn show_outcome(op: &str, exit: Exit, found: Option<&Entry>, reply: Option<&str>) -> DemoResult {
    match (exit, found, reply) {
        (
            Exit::Complete,
            Some(Entry {
                sequence,
                action: Action::Assistant { text, calls },
                ..
            }),
            Some(expected),
        ) if text == expected && calls.is_empty() => {
            println!("{op} 的回复位于本地第 {sequence} 条记录。");
        }
        (Exit::Failed(Failure::Model(CallError::OutcomeUnknown)), None, None) => {
            println!("{op} 未找到本地回复，模型请求结果未知。已暂停，请核实原请求，未重发。");
        }
        _ => return Err("本地回复与任务结果不符，暂停核查".into()),
    }
    Ok(())
}

struct Order {
    binding: Binding,
    op: &'static str,
    model: ai::Model,
    change: &'static str,
    attempt: OnceLock<Attempt>,
}

struct Attempt {
    call: String,
    number: u16,
    anchor: Vec<u8>,
}

impl Order {
    fn load_anchor(&self) -> DemoResult<ReplyAnchor> {
        let attempt = self.attempt.get().ok_or("缺少准备记录，暂停核查")?;
        if attempt.call.is_empty() || attempt.number != 1 || attempt.anchor.len() > 4096 {
            return Err("准备记录异常，暂停核查".into());
        }
        Ok(serde_json::from_slice(&attempt.anchor)?)
    }

    fn matches_request(&self, input: &ai::Request<'_>) -> bool {
        input.model == &self.model
            && input.context.system.as_deref() == Some(INSTRUCTIONS)
            && input.context.tools.is_empty()
            && matches!(input.context.messages.as_slice(), [Message::User(s)] if s == self.change)
    }
}

struct Host(Arc<Order>);

struct Capture {
    order: Arc<Order>,
    anchor: ReplyAnchor,
}

impl Recording for Host {
    fn bind(&mut self, site: Sampling<'_>) -> Result<Arc<dyn Recorder>, Failure> {
        if site.binding != &self.0.binding
            || site.model != &self.0.model
            || site.product_revision != Headline.revision()
            || (site.begin, site.head, site.round) != (1, 1, 1)
            || site.reply_anchor.head() != site.head
        {
            return Err(Failure::Policy);
        }
        Ok(Arc::new(Capture {
            order: self.0.clone(),
            anchor: site.reply_anchor,
        }))
    }
}

#[async_trait::async_trait]
impl Recorder for Capture {
    async fn record(&self, _: ai::Prepared<'_>) -> Result<(), CallError> {
        Err(CallError::Recording)
    }

    async fn record_attempt(
        &self,
        input: ai::Request<'_>,
        prepared: ai::Prepared<'_>,
    ) -> Result<(), CallError> {
        let order = &self.order;
        if !order.matches_request(&input)
            || prepared.body != &json!({"change": order.change})
            || prepared.model != order.model.id()
            || prepared.call_id.is_empty()
            || prepared.attempt != 1
        {
            return Err(CallError::Recording);
        }
        // 在允许发送前，将本次调用身份及锚点一起存到原请求上。
        order
            .attempt
            .set(Attempt {
                call: prepared.call_id.into(),
                number: prepared.attempt,
                anchor: serde_json::to_vec(&self.anchor).map_err(|_| CallError::Recording)?,
            })
            .map_err(|_| CallError::Recording)
    }
}

struct Offline {
    reply: Option<&'static str>,
    sends: Arc<AtomicUsize>,
}
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        match input.context.messages.as_slice() {
            [Message::User(change)] => Ok(json!({"change":change})),
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, _: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, Ordering::Relaxed);
        let text = self.reply.ok_or(CallError::OutcomeUnknown)?;
        out.emit(Part::Text(text.into())).await?;
        out.emit(Part::End(ai::Stop::Complete)).await
    }
}

const INSTRUCTIONS: &str = "为更新说明拟一个简短标题。";
struct Headline;
#[async_trait::async_trait]
impl Product for Headline {
    fn revision(&self) -> String {
        "headline-v1".into()
    }
    fn instructions(&self) -> String {
        INSTRUCTIONS.into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "无可用工具".into(),
            failed: true,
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

struct Silent;
#[async_trait::async_trait]
impl Interaction for Silent {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}
