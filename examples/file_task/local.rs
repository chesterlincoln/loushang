//! 只用于当前临时目录和合成文本，不接受网络输入。
use loushang::{
    ai::{
        Adapter, CallError, CallOptions, Catalog, Message, Model, Output, Part, Request, Stop, Tool,
    },
    harness::{Binding, Session, governance::Turn},
    hosting::WorkspaceRoots,
    production::coding::Coding,
};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::DirBuilderExt};

pub type Error = Box<dyn std::error::Error>;

pub fn sample() -> Result<(tempfile::TempDir, WorkspaceRoots), Error> {
    let home = tempfile::tempdir()?;
    let repo = home.path().join("repo");
    let state = home.path().join("state");
    fs::create_dir(&repo)?;
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    fs::write(repo.join("sum.rs"), "fn sum() -> u32 { 0 }\n")?;
    let roots = WorkspaceRoots::open(repo, state, &[])?;
    Ok((home, roots))
}

pub fn open(home: &tempfile::TempDir, coding: &Coding) -> Result<(Session, Model), Error> {
    let model = Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let binding = Binding {
        product: "coding.files.v1".into(),
        workspace: coding.identity().into(),
        session: "local".into(),
        model: model.id().to_string(),
    };
    let writer = Session::open(home.path().join("state"), binding)?;
    Ok((writer, model))
}

// 仅允许一次调用。收到匹配回执后才生成答复。
pub struct Script {
    pub tools: Vec<Tool>,
    pub system: String,
    pub args: Value,
    pub reply: fn(bool, &str) -> Option<&'static str>,
}

impl Script {
    pub fn turn(self, model: &Model) -> Turn {
        let mut turn = Turn::new(model.clone());
        turn.options = CallOptions::with_adapter(self);
        turn
    }
}

#[async_trait::async_trait]
impl Adapter for Script {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        if r.context.tools != self.tools || r.context.system.as_ref() != Some(&self.system) {
            return Err(CallError::Protocol);
        }
        match r.context.messages.as_slice() {
            [Message::User(_)] if self.tools.is_empty() => Ok(json!("本轮没有工具")),
            [Message::User(_)] => Ok(Value::Null),
            [
                Message::User(_),
                Message::Assistant(_),
                Message::Tool {
                    id,
                    failed,
                    content,
                },
            ] if id == "one" => (self.reply)(*failed, content)
                .map(Value::from)
                .ok_or(CallError::Protocol),
            _ => Err(CallError::Protocol),
        }
    }
    async fn send(&self, payload: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(answer) = payload.as_str() {
            out.emit(Part::Text(answer.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let first = self.tools.first().ok_or(CallError::Protocol)?;
        out.emit(Part::ToolStart {
            index: 0,
            id: "one".into(),
            name: first.name.clone(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: self.args.to_string(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}
