//! 只为合成目录提供受管入口和本机替身。按模型实际收件决定下一步。
use loushang::{
    agent::Failure,
    ai::{Adapter, CallError, Message, Output, Part, Request, Stop},
    harness::{
        Action, Binding, Entry,
        governance::Interaction,
        managed::{Access, Control},
        tools::{Change, Registration},
    },
    hosting::WorkspaceRoots,
};
use serde_json::{Value, json};

pub struct Host<'a> {
    pub roots: &'a WorkspaceRoots,
    pub binding: Binding,
    pub allow: bool,
    pub answer: String,
    pub report: Option<String>,
}
fn allowed(rows: &[Registration]) -> bool {
    rows.iter()
        .all(|r| r.source == "coding" && (r.allowed || r.name == "grep"))
        && rows.iter().map(|r| r.name.as_str()).eq(super::TOOLS)
}
impl Control for Host<'_> {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        if b != &self.binding {
            return false;
        }
        match a {
            Access::Bind(_, names) => names == super::TOOLS,
            Access::Publish(rows) => self.allow && allowed(rows),
            Access::Edit(Change::ResetAll) | Access::Read | Access::Run { recorded: false } => true,
            _ => false,
        }
    }
}
#[async_trait::async_trait]
impl Interaction for Host<'_> {
    fn verify(&self) -> Result<(), Failure> {
        self.roots.verify().map_err(|_| Failure::Policy)
    }
    fn committed(&mut self, entry: &Entry) {
        // 仅此合成会话。只保存最后一份已提交的成功观察所对应的本地报告号。
        if self.verify().is_ok()
            && let Action::Observe {
                content,
                failed: false,
                ..
            } = &entry.action
        {
            self.report = serde_json::from_str::<Value>(content)
                .ok()
                .and_then(|v| v["id"].as_str().map(str::to_owned));
        }
    }
    fn text(&mut self, text: &str) {
        if self.verify().is_ok() {
            self.answer.push_str(text)
        }
    }
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
}

pub struct ModelStub(pub bool);

fn step(id: &str, data: &Value) -> Result<Value, CallError> {
    let rows = &data["rows"];
    let call = |key: &str, name: &str, term: &str| json!([key,name,{"term":term,"cursor":""}]);
    match id {
        "top" if rows == &json!([{"path":"src","kind":"directory"}]) => {
            Ok(call("files", "find", "src/"))
        }
        "files" if rows == &json!([{"path":"src/bill.rs"},{"path":"src/unit.rs"}]) => {
            Ok(call("hits", "grep", "E_ZERO"))
        }
        "hits"
            if rows
                == &json!([{"path":"src/bill.rs","line":2,"byte":8},{"path":"src/unit.rs","line":1,"byte":0}]) =>
        {
            let id = data["id"].as_str().ok_or(CallError::Protocol)?;
            Ok(json!(format!(
                "{id}\nsrc/bill.rs 第 2 行\nsrc/unit.rs 第 1 行\n"
            )))
        }
        _ => Err(CallError::Protocol),
    }
}

fn menu(full: bool, r: &Request<'_>) -> Result<Value, CallError> {
    let ctx = r.context;
    let names = if full {
        &super::TOOLS[..]
    } else {
        &super::TOOLS[..2]
    };
    if !ctx
        .tools
        .iter()
        .map(|t| t.name.as_str())
        .eq(names.iter().copied())
    {
        return Err(CallError::Protocol);
    }
    let system = ctx.system.as_deref().ok_or(CallError::Protocol)?;
    let scope: Value = serde_json::from_str(system.lines().last().ok_or(CallError::Protocol)?)
        .map_err(|_| CallError::Protocol)?;
    if scope != json!({"tree":".","suffixes":["rs"]}) || system.contains("private") {
        return Err(CallError::Protocol);
    }
    Ok(scope)
}
fn complete(content: &str) -> Result<Value, CallError> {
    let data: Value = serde_json::from_str(content).map_err(|_| CallError::Protocol)?;
    if data["incomplete"] != false || data["truncated"] != false || !data["id"].is_string() {
        return Err(CallError::Protocol);
    }
    Ok(data)
}

#[async_trait::async_trait]
impl Adapter for ModelStub {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let ctx = r.context;
        let scope = menu(self.0, &r)?;
        match ctx.messages.last() {
            Some(Message::User(_)) if self.0 => {
                Ok(json!(["top","ls",{"term":scope["tree"],"cursor":""}]))
            }
            Some(Message::User(_)) => Ok(json!("内容检索已停用。")),
            Some(Message::Tool {
                id,
                failed: false,
                content,
            }) if !content.contains("private") => step(id, &complete(content)?),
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
