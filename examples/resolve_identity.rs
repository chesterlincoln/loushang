//! 受信宿主使用临时目录和本地草稿。默认拒绝编辑，--approve 允许一次。
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{Action, Binding, Entry, Error, Session, governance::*},
};
use serde_json::json;
use std::{os::unix::fs::PermissionsExt, time::Duration};

#[derive(Default)]
struct Draft {
    writes: usize,
    title: String,
}
#[async_trait::async_trait]
impl Product for Draft {
    fn instructions(&self) -> String {
        "编辑草稿标题".into()
    }
    fn revision(&self) -> String {
        "draft.v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "rename".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","properties":{"title":{"type":"string"}},"required":["title"],"additionalProperties":false}),
        }]
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        Request::Approval {
            summary: format!("改为 {}", c.arguments["title"]),
            version: format!("draft-{}:{}", self.writes, c.arguments),
        }
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        version: &str,
        cancel: &Cancellation,
    ) -> Result<Outcome, Failure> {
        let Some(title) = c.arguments["title"].as_str() else {
            return Err(Failure::Policy);
        };
        if cancel.is_cancelled()
            || self.writes != 0
            || c.name != "rename"
            || !matches!(self.inspect(c), Request::Approval{version:current,..} if current==version)
        {
            return Ok(Outcome {
                content: "已取消或草稿已变".into(),
                failed: true,
            });
        }
        self.title = title.into();
        self.writes += 1;
        Ok(Outcome {
            content: "已保存".into(),
            failed: false,
        })
    }
}
struct Reader {
    allow: bool,
    asked: usize,
}
#[async_trait::async_trait]
impl Interaction for Reader {
    fn text(&mut self, _: &str) {}
    fn committed(&mut self, _: &Entry) {}
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        if let Action::Propose { summary, .. } = &e.action {
            self.asked += 1;
            println!(
                "{}提案 #{} {summary}",
                if self.allow { "批准" } else { "拒绝" },
                e.sequence
            );
            return Some(self.allow);
        }
        None
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let binding = Binding {
        session: "demo".into(),
        product: "draft".into(),
        workspace: "private".into(),
        model: "offline".into(),
    };
    let mut s = Session::open(dir.path(), binding.clone())?;
    // 此独立宿主持有自己的私有目录，示例请求均为手工构造的合格单项输入。
    s.apply(
        "ask",
        Action::Begin {
            prompt: "修改标题".into(),
        },
    )?;
    let allow = std::env::args_os().nth(1).is_some_and(|s| s == "--approve");
    let mut reader = Reader { allow, asked: 0 };
    let mut draft = Draft::default();
    for (op, title) in [("first", "周记"), ("changed", "月报")] {
        let call = ToolCall {
            id: "edit-1".into(),
            name: "rename".into(),
            arguments: json!({"title":title}),
        };
        let key = call_key(&draft, &call).ok_or("工具未注册")?;
        let action = Action::Assistant {
            text: String::new(),
            calls: vec![key],
        };
        match s.apply(op, action.clone()) {
            Ok(receipt) if op == "first" && receipt.fresh && !receipt.permits_execution() => {
                let outcome = Run {
                    session: &mut s,
                    product: &mut draft,
                    ui: &mut reader,
                    approval_timeout: Duration::from_secs(30),
                }
                .handle(&call, &Cancellation::new())
                .await
                .map_err(|_| "无法确认工具结果")?;
                if outcome.failed == allow
                    || draft.writes != usize::from(allow)
                    || draft.title != if allow { title } else { "" }
                {
                    return Err("处置与预期不符".into());
                }
                // 固定操作号重交已确认的助手消息，不再交付工具。
                let retry = s.apply(op, action)?;
                if retry.fresh || retry.permits_execution() || retry.sequence != receipt.sequence {
                    return Err("重试取得新授权".into());
                }
            }
            Err(Error::Conflict) if op == "changed" => {
                println!("同一调用改参被拦截，未发起第二次审批")
            }
            Err(error) => return Err(error.into()),
            Ok(_) => return Err("意外的调用回执".into()),
        }
    }
    if reader.asked != 1 {
        return Err("审批数不符".into());
    }
    let finish = Action::Finish {
        success: allow,
        reason: if allow { "已保存" } else { "已拒绝" }.into(),
    };
    // 收尾后模拟回执丢失。原写者释放，受信宿主在同一私有来源重新核对。
    s.apply("stop", finish.clone())?;
    drop(s);
    let view = Session::inspect(dir.path(), &binding)?.ok_or("找不到原会话")?;
    let original = view.find("stop").ok_or("确认未知，停止处理")?;
    if original.action != finish {
        return Err("收尾事实冲突".into());
    }
    let mut writer = Session::open(dir.path(), binding)?;
    let ack = writer.apply("stop", finish)?;
    if ack.fresh || ack.permits_execution() || original.sequence != ack.sequence {
        return Err("收尾回执不符".into());
    }
    println!(
        "重开查到原收尾 #{}，审批一次，写入 {} 次",
        ack.sequence, draft.writes
    );
    Ok(())
}
