//! 只为合成目录提供受管入口和本机替身。按模型实际收件决定下一步。
use loushang::{
    agent::Failure,
    ai::{Adapter, CallError, Message, Output, Part, Request, Stop},
    harness::{
        Binding, Entry,
        governance::Interaction,
        managed::{Access, Control},
    },
    hosting::WorkspaceRoots,
};
use serde_json::{Value, json};

pub struct Host<'a> {
    pub roots: &'a WorkspaceRoots,
    pub binding: Binding,
    pub allow: bool,
    pub answer: String,
}
impl Control for Host<'_> {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        if b != &self.binding {
            return false;
        }
        match a {
            Access::Bind(_, names) => names == super::TOOLS,
            Access::Publish(rows) => {
                self.allow
                    && rows.iter().all(|r| r.source == "coding" && r.allowed)
                    && rows.iter().map(|r| r.name.as_str()).eq(super::TOOLS)
            }
            Access::Read | Access::Run { recorded: false } => true,
            _ => false,
        }
    }
}
#[async_trait::async_trait]
impl Interaction for Host<'_> {
    fn verify(&self) -> Result<(), Failure> {
        self.roots.verify().map_err(|_| Failure::Policy)
    }
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, text: &str) {
        if self.verify().is_ok() {
            self.answer.push_str(text)
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
}

fn checked_menu(system: &str) -> Result<Value, CallError> {
    let menu: Value = serde_json::from_str(system.lines().last().ok_or(CallError::Protocol)?)
        .map_err(|_| CallError::Protocol)?;
    if system.contains("private") || menu[0]["allowed"] != json!([2, 3]) {
        return Err(CallError::Protocol);
    }
    Ok(menu)
}

pub struct ModelStub;
fn step(row: &Value, id: &str, failed: bool, content: &str) -> Result<Value, CallError> {
    let data: Value = serde_json::from_str(content).unwrap_or(Value::Null);
    let call = |id: &str, start: usize| json!([id,"read_lines",{"path":row["path"],"version":row["version"],"start":start,"end":3}]);
    match (id, failed) {
        ("typo", true) if data["code"] == "path" => Ok(call("hit", 3)),
        ("hit", false) if data["text"] == "amount(unit)\n" => Ok(call("context", 2)),
        ("context", false) if data["text"] == "let unit = base();\namount(unit)\n" => {
            Ok(json!(["unit","read",{"path":"unit.rs"}]))
        }
        ("unit", false) if content == "fn base() -> u32 { 0 }\n" => Ok(json!(
            "bill.rs 第 2–3 行传入 unit。\nunit.rs 的 base 返回 0。"
        )),
        _ => Err(CallError::Protocol),
    }
}

#[async_trait::async_trait]
impl Adapter for ModelStub {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let ctx = r.context;
        if !ctx.tools.iter().map(|t| t.name.as_str()).eq(super::TOOLS) {
            return Err(CallError::Protocol);
        }
        let system = ctx.system.as_deref().ok_or(CallError::Protocol)?;
        let menu = checked_menu(system)?;
        match ctx.messages.last() {
            Some(Message::User(_)) => Ok(
                json!(["typo","read_lines",{"path":"bll.rs","version":menu[0]["version"],"start":3,"end":3}]),
            ),
            Some(Message::Tool {
                id,
                failed,
                content,
            }) if !content.contains("private") => step(&menu[0], id, *failed, content),
            _ => Err(CallError::Protocol),
        }
    }
    async fn send(&self, p: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(answer) = p.as_str() {
            out.emit(Part::Text(answer.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: p[0].as_str().ok_or(CallError::Protocol)?.into(),
            name: p[1].as_str().ok_or(CallError::Protocol)?.into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: p[2].to_string(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
