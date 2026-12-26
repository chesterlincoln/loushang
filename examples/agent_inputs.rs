//! 运行期间追加要求，先补充当前工作，随后处理另一项请求。
use loushang::{
    agent::{self, Control, Exit, Failure, InputKind, Limits, Sample},
    ai::*,
};
use serde_json::Value;

struct Editor {
    history: Context,
    pending: Vec<(InputKind, String)>,
    replies: Vec<String>,
}

#[async_trait::async_trait]
impl agent::Host for Editor {
    async fn accept_input(&mut self, kind: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        let Some(index) = self.pending.iter().position(|(k, _)| *k == kind) else {
            return Ok(false);
        };
        // 此离线宿主以内存历史作为提交点，每次只接一条。
        let text = self.pending[index].1.clone();
        self.history.messages.push(Message::User(text));
        // 持久宿主应先核实对应的提交收据，再从队列移除。
        self.pending.remove(index);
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
            options: CallOptions::with_adapter(Offline),
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.history.messages.push(reply.clone().into());
        self.replies.push(reply.text.clone());
        println!("{}", reply.text);
        if self.replies.len() == 1 {
            // 模拟首轮提交期间收到两条指令。
            self.pending.push((InputKind::FollowUp, "生成周报".into()));
            self.pending
                .push((InputKind::Steering, "给摘要加上来源".into()));
        }
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }
}

#[tokio::main]
async fn main() {
    let mut editor = Editor {
        history: Context::user("写摘要"),
        pending: vec![],
        replies: vec![],
    };
    let report = agent::run(
        &mut editor,
        Limits { turns: 2, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!((report.exit, report.turns), (Exit::Complete, 2));
    assert_eq!(editor.replies, ["写摘要", "给摘要加上来源"]);
    assert_eq!(editor.pending.len(), 1);
    // 仅在已确认最后一条是完整助手回复后，给剩余请求单独的预算。
    let next = agent::continue_after_reply(
        &mut editor,
        Limits { turns: 1, tools: 0 },
        Cancellation::new(),
    )
    .await;
    assert_eq!((next.exit, next.turns), (Exit::Complete, 1));
    assert_eq!(editor.replies, ["写摘要", "给摘要加上来源", "生成周报"]);
    assert!(editor.pending.is_empty());
}

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, req: Request<'_>) -> Result<Value, CallError> {
        match req.context.messages.last() {
            Some(Message::User(s)) => Ok(Value::String(s.clone())),
            _ => Err(CallError::Unavailable),
        }
    }
    async fn send(&self, value: &Value, out: &Output) -> Result<(), CallError> {
        let text = value.as_str().ok_or(CallError::Unavailable)?;
        out.emit(Part::Text(text.to_owned())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
