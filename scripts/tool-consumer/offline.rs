//! 收件箱的本地模型替身，示例与契约共用。不读取网络凭证。
use loushang::{
    ai::{Adapter, CallError, CallOptions, Message, Model, Output, Part, Request, Stop},
    harness::governance::Turn,
};
use serde_json::{Value, json};

struct InboxModel(&'static str);

impl InboxModel {
    fn paired(&self, id: &str, reply: &loushang::ai::Reply) -> bool {
        let [call] = reply.calls.as_slice() else {
            return false;
        };
        id == self.0 && call.id == id && call.name == "archive" && call.arguments == json!({})
    }
}

pub fn turn(model: &Model, id: &'static str) -> Turn {
    let mut turn = Turn::new(model.clone());
    turn.options = CallOptions::with_adapter(InboxModel(id));
    turn
}

#[async_trait::async_trait]
impl Adapter for InboxModel {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let ctx = r.context;
        if ctx.tools.is_empty() {
            return Ok(json!("本轮没有工具"));
        }
        if ctx.tools.len() != 1 || ctx.tools[0].name != "archive" {
            return Err(CallError::Protocol);
        }
        match ctx.messages.as_slice() {
            [Message::User(_)] => Ok(Value::Null),
            [
                Message::User(_),
                Message::Assistant(reply),
                Message::Tool {
                    id,
                    failed,
                    content,
                },
            ] if self.paired(id, reply) => Ok(json!([id, failed, content])),
            _ => Err(CallError::Protocol),
        }
    }

    async fn send(&self, payload: &Value, out: &Output) -> Result<(), CallError> {
        if payload.is_null() {
            out.emit(Part::ToolStart {
                index: 0,
                id: self.0.into(),
                name: "archive".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            return out.emit(Part::End(Stop::ToolUse)).await;
        }
        // 只有第二轮实际送达的载荷才可生成对应回执。
        let text = if *payload == json!([self.0, true, "用户拒绝了本次操作"]) {
            "已收到拒绝"
        } else if *payload == json!([self.0, false, "已记录"]) {
            "已收到成功"
        } else if *payload == json!("本轮没有工具") {
            "本轮没有工具"
        } else {
            return Err(CallError::Protocol);
        };
        out.emit(Part::Text(text.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
