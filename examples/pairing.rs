//! 在全新离线会话中识别配置冲突。已有会话须先核对原操作和授权。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Pairing},
    harness::{Binding, Entry, Session, governance::*},
};
use serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, time::Duration};

struct Editor;

#[async_trait::async_trait]
impl Product for Editor {
    fn revision(&self) -> String {
        "titles-v1".into()
    }
    fn instructions(&self) -> String {
        "生成一句标题".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "未开放工具".into(),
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

struct Local;

#[async_trait::async_trait]
impl ai::Adapter for Local {
    fn prepare(&self, req: ai::Request<'_>) -> Result<Value, CallError> {
        match req.context.messages.as_slice() {
            [ai::Message::User(topic)] if topic == "春季图书推荐" => Ok(json!("春日书单")),
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        let title = body.as_str().ok_or(CallError::InvalidInput)?;
        out.emit(ai::Part::Text(title.into())).await?;
        out.emit(ai::Part::End(ai::Stop::Complete)).await
    }
}

#[derive(Default)]
struct Reader(String);

#[async_trait::async_trait]
impl Interaction for Reader {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, chunk: &str) {
        self.0.push_str(chunk);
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
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "new".into(),
        product: "titles".into(),
        workspace: "desk".into(),
        model: model.id().to_string(),
    };
    let mut session = Session::open(root.path(), binding.clone())?;
    let mut reader = Reader::default();
    let mut run = Run {
        session: &mut session,
        product: &mut Editor,
        ui: &mut reader,
        approval_timeout: Duration::from_secs(30),
    };
    // 故意误用为独立历史清洗设置的参数。
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Local);
    turn.options.pairing = Pairing::DropUnpaired;
    if !matches!(
        run.start("title", "春季图书推荐", turn.clone()).await,
        Err(Failure::Policy)
    ) || !run.session.since(0)?.is_empty()
    {
        return Err("未能确认准入拒绝，请核对本地记录".into());
    }
    println!("未受理，当前会话只支持严格配对。");
    // 本示例确认来源为空，任务也无需修复历史，主动选择严格策略。
    turn.options.pairing = Pairing::Strict;
    match run.start("title", "春季图书推荐", turn).await {
        Ok(Start::Finished(report)) if report.exit == Exit::Complete => {}
        _ => return Err("生成中止，请先核对提交情况".into()),
    }
    drop(session);
    let reopened = Session::open(root.path(), binding)?;
    if reader.0 != "春日书单" || reopened.since(0)?.len() != 3 {
        return Err("标题或提交记录与预期不符".into());
    }
    println!("已用原操作号完成，标题为《{}》。", reader.0);
    Ok(())
}
