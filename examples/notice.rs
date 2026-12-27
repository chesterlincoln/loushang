//! 离线核对公告。单写者先提交草稿，再显式处理两种来源的更新。
mod agent_bulletin;

use loushang::{agent::*, ai::*};
use serde_json::{Value, json};

struct Bulletin {
    history: Context,
    notice: Option<&'static str>,
    correction: Option<&'static str>,
    receipts: Vec<InputKind>,
}

#[async_trait::async_trait]
impl Host for Bulletin {
    async fn accept_input(&mut self, source: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        let slot = match source {
            InputKind::Mailbox => &mut self.notice,
            InputKind::Steering => &mut self.correction,
            _ => return Ok(false),
        };
        let Some(text) = *slot else { return Ok(false) };
        self.history.messages.push(Message::User(text.into()));
        self.receipts.push(source);
        *slot = None;
        Ok(true)
    }
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .map_err(|_| Failure::Policy)?
            .resolve("deepseek:deepseek-v4-pro")
            .map_err(|_| Failure::Policy)?
            .clone();
        Ok(Sample {
            model,
            context: self.history.clone(),
            options: CallOptions::with_adapter(Writer),
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        if reply.stop != Stop::Complete || !reply.calls.is_empty() {
            return Err(Failure::Policy);
        }
        self.history.messages.push(reply.clone().into());
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }
}

struct Writer;
#[async_trait::async_trait]
impl Adapter for Writer {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        match request.context.messages.as_slice() {
            [Message::User(start)] if start == "拟开馆公告" => Ok(json!("开馆时间待核对")),
            [
                Message::User(_),
                Message::Assistant(draft),
                Message::User(time),
                Message::User(note),
            ] if draft.text == "开馆时间待核对"
                && time == "核查结果：周一九点"
                && note == "用二十四小时制" =>
            {
                Ok(json!("周一 09:00 开馆"))
            }
            _ => Err(CallError::Protocol),
        }
    }
    async fn send(&self, input: &Value, out: &Output) -> Result<(), CallError> {
        let text = input.as_str().ok_or(CallError::Protocol)?;
        out.emit(Part::Text(text.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    agent_bulletin::launch("notice", demonstrate()).await
}

async fn demonstrate() -> Result<(), &'static str> {
    let mut desk = Bulletin {
        history: Context::user("拟开馆公告"),
        notice: None,
        correction: None,
        receipts: vec![],
    };
    let budget = Limits { turns: 1, tools: 0 };
    let expected = Report {
        turns: 1,
        tools: 0,
        exit: Exit::Complete,
    };
    let first = run(&mut desk, budget, Cancellation::new()).await;
    if first != expected
        || !matches!(desk.history.messages.last(), Some(Message::Assistant(a)) if a.text == "开馆时间待核对")
    {
        return Err("请先核对草稿提交记录");
    }
    // 助手完整回复已提交。宿主明确拨给修订一次采样。
    desk.correction = Some("用二十四小时制");
    desk.notice = Some("核查结果：周一九点");
    let second = continue_after_reply(&mut desk, budget, Cancellation::new()).await;
    if second != expected || desk.receipts != [InputKind::Mailbox, InputKind::Steering] {
        return Err("请先核对交付记录");
    }
    let Some(Message::Assistant(answer)) = desk.history.messages.last() else {
        return Err("缺少已提交公告");
    };
    if answer.text != "周一 09:00 开馆" {
        return Err("公告与通知或纠正不符");
    }
    println!(
        "{}。\n已交付一条核查通知。\n已交付一条用户纠正。",
        answer.text
    );
    Ok(())
}
