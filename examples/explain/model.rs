//! 故意给出同报告号、错误行号。第二次装配按真实工具反馈继续。
use loushang::ai::{Adapter, CallError, Message, Output, Part, Request, Stop};
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
pub struct Stub {
    pub mixed: bool,
    pub sends: Arc<AtomicUsize>,
}
fn wrong(content: &str) -> Result<Value, CallError> {
    let data: Value = serde_json::from_str(content).map_err(|_| CallError::Protocol)?;
    let id = data["id"].as_str().ok_or(CallError::Protocol)?;
    if data["rows"][0]["line"] != 2 {
        return Err(CallError::Protocol);
    }
    Ok(json!(format!("{id} src/bill.rs 第 99 行")))
}
fn lines(system: &str) -> Result<Value, CallError> {
    let data: Value = serde_json::from_str(system.lines().last().ok_or(CallError::Protocol)?)
        .map_err(|_| CallError::Protocol)?;
    let source = &data[0];
    Ok(
        json!(["line","read_lines",{"path":source["path"],"version":source["version"],"start":source["allowed"][0],"end":source["allowed"][1]}]),
    )
}
fn next(id: &str, content: &str, system: &str) -> Result<Value, CallError> {
    match id {
        "hits" => wrong(content),
        "files" if content.contains("src/bill.rs") => lines(system),
        "line" if content.contains("E_ZERO") => Ok(json!(["guide","read",{"path":"guide.md"}])),
        "guide" if content == "zero rejected" => Ok(json!("第 98 行")),
        _ => Err(CallError::Protocol),
    }
}
#[async_trait::async_trait]
impl Adapter for Stub {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let ctx = r.context;
        if !ctx
            .tools
            .iter()
            .map(|t| t.name.as_str())
            .eq(super::tools(self.mixed).iter().copied())
        {
            return Err(CallError::Protocol);
        }
        let system = ctx.system.as_deref().ok_or(CallError::Protocol)?;
        if system.contains("PRIVATE") {
            return Err(CallError::Protocol);
        }
        match ctx.messages.last() {
            Some(Message::User(_)) if self.mixed => {
                Ok(json!(["files","find",{"term":"bill","cursor":""}]))
            }
            Some(Message::User(_)) => Ok(json!(["hits","grep",{"term":"E_ZERO","cursor":""}])),
            Some(Message::Tool {
                id,
                content,
                failed: false,
            }) if !content.contains("PRIVATE") => next(id, content, system),
            _ => Err(CallError::Protocol),
        }
    }
    async fn send(&self, p: &Value, out: &Output) -> Result<(), CallError> {
        self.sends.fetch_add(1, Ordering::SeqCst);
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
