//! 受信的离线收件箱。只处理本程序提交的无参调用，无模型或外部服务。
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Entry, Session,
        governance::{Interaction, Outcome, Product, Request, Run, call_key},
    },
};
use serde_json::json;
use std::{fs::Permissions, os::unix::fs::PermissionsExt, time::Duration};
use tempfile::TempDir;

/// 当前装配、产品版本与实际记录的调用 ID。两个配置共用一个处理程序。
pub struct Inbox {
    pub tool: Option<&'static str>,
    pub revision: u64,
    pub recorded: Vec<String>,
}

impl Inbox {
    pub fn new(tool: &'static str) -> Self {
        Self {
            tool: Some(tool),
            revision: 1,
            recorded: Vec::new(),
        }
    }
}

#[async_trait::async_trait]
impl Product for Inbox {
    fn instructions(&self) -> String {
        "记录收件箱操作".into()
    }

    fn tools(&self) -> Vec<Tool> {
        self.tool
            .into_iter()
            .map(|name| Tool {
                name: name.into(),
                description: self.instructions(),
                parameters: json!({"type":"object","additionalProperties":false}),
            })
            .collect()
    }

    fn revision(&self) -> String {
        format!("inbox/{}", self.revision)
    }

    fn inspect(&self, call: &ToolCall) -> Request {
        Request::Approval {
            summary: format!("记录 {}", call.name),
            version: self.revision(),
        }
    }

    async fn perform(
        &mut self,
        call: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if cancel.is_cancelled()
            || version != self.revision()
            || self.tool != Some(call.name.as_str())
            || call.arguments != json!({})
        {
            return Ok(Outcome {
                content: "未执行".into(),
                failed: true,
            });
        }
        self.recorded.push(call.id.clone());
        Ok(Outcome {
            content: "已记录".into(),
            failed: false,
        })
    }
}

/// 模拟受信宿主刚收到的一次请求。新目录只属于此次演示。
pub fn begin(
    product: &dyn Product,
) -> Result<(TempDir, Session, ToolCall), Box<dyn std::error::Error>> {
    let tools = product.tools();
    let [tool] = tools.as_slice() else {
        return Err("本演示需要恰好一个工具".into());
    };
    let call = ToolCall {
        id: "one".into(),
        name: tool.name.clone(),
        arguments: json!({}),
    };
    let key = call_key(product, &call).ok_or("工具不可用")?;
    let dir = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "demo".into(),
        product: "inbox".into(),
        workspace: "private".into(),
        model: "offline".into(),
    };
    let mut session = Session::open(dir.path(), binding)?;
    session.apply(
        "ask",
        Action::Begin {
            prompt: product.instructions(),
        },
    )?;
    session.apply(
        "reply",
        Action::Assistant {
            text: String::new(),
            calls: vec![key],
        },
    )?;
    Ok((dir, session, call))
}

// 只在本地模拟一次应答。真实托管桥还需实现 verify 核对原控制权。
struct Reply(bool);

#[async_trait::async_trait]
impl Interaction for Reply {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(self.0)
    }
}

pub async fn handle(
    session: &mut Session,
    product: &mut dyn Product,
    call: &ToolCall,
    allow: bool,
    cancel: &Cancellation,
) -> Result<Outcome, Failure> {
    Run {
        session,
        product,
        ui: &mut Reply(allow),
        approval_timeout: Duration::from_secs(15),
    }
    .handle(call, cancel)
    .await
}
