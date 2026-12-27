//! 受信宿主的离线计数器。只替换当前表和产品修订。
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{
        Action, Binding, Entry, Session,
        governance::{Interaction, Outcome, Product, Request, call_key},
    },
};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

pub struct Counter {
    pub tool: Option<&'static str>,
    pub revision: &'static str,
    pub effects: usize,
}

impl Counter {
    pub fn new(name: &'static str) -> Self {
        Self {
            tool: Some(name),
            revision: "v1",
            effects: 0,
        }
    }
}

#[async_trait::async_trait]
impl Product for Counter {
    fn instructions(&self) -> String {
        "记录一次操作".into()
    }
    fn revision(&self) -> String {
        self.revision.into()
    }
    fn tools(&self) -> Vec<Tool> {
        self.tool
            .into_iter()
            .map(|name| Tool {
                name: name.into(),
                description: self.instructions(),
                parameters: serde_json::json!({"type":"object","additionalProperties":false}),
            })
            .collect()
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        Request::Approval {
            summary: format!("{} 计数加一", c.name),
            version: self.revision(),
        }
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if cancel.is_cancelled()
            || version != self.revision
            || Some(c.name.as_str()) != self.tool
            || c.arguments != serde_json::json!({})
        {
            return Ok(Outcome {
                failed: true,
                content: "未执行".into(),
            });
        }
        self.effects += 1;
        Ok(Outcome {
            failed: false,
            content: "已计数".into(),
        })
    }
}

pub struct Review(pub bool);
#[async_trait::async_trait]
impl Interaction for Review {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, _: &Entry) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(self.0)
    }
}

pub fn pending(
    product: &dyn Product,
) -> Result<(tempfile::TempDir, Session, ToolCall), Box<dyn std::error::Error>> {
    let name = product
        .tools()
        .into_iter()
        .next()
        .ok_or("本配置无工具")?
        .name;
    let call = ToolCall {
        id: "one".into(),
        name,
        arguments: serde_json::json!({}),
    };
    let key = call_key(product, &call).ok_or("无此工具")?;
    let home = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let mut session = Session::open(
        home.path(),
        Binding {
            session: "demo".into(),
            product: "counter".into(),
            workspace: "local".into(),
            model: "offline".into(),
        },
    )?;
    session.apply(
        "ask",
        Action::Begin {
            prompt: "计数".into(),
        },
    )?;
    session.apply(
        "reply",
        Action::Assistant {
            text: String::new(),
            calls: vec![key],
        },
    )?;
    Ok((home, session, call))
}
