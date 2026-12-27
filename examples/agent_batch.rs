//! 离线核对三项库存。第二项查询失联时，展示如何区分已知结果与未决交付。
//! 一次性内存示例，不做持久化。真实宿主在交付前另需校验来源和权限。
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};

struct Inventory {
    context: Context,
    pending: Option<String>,
}

#[async_trait::async_trait]
impl Host for Inventory {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        if self.pending.is_some() {
            return Err(Failure::Unresolved);
        }
        let model = Catalog::from_json(include_str!("../data/lab.json"))
            .and_then(|catalog| catalog.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        Ok(Sample {
            model,
            context: self.context.clone(),
            options: CallOptions::with_adapter(Offline),
        })
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        // 整批一次确认，使用完整会话逐项检查，不能根据当前预览启动查询。
        for message in &self.context.messages {
            if let Message::Assistant(prior) = message
                && prior
                    .calls
                    .iter()
                    .any(|old| reply.calls.iter().any(|new| new.id == old.id))
            {
                return Err(Failure::Duplicate);
            }
        }
        self.context.messages.push(reply.clone().into());
        Ok(())
    }

    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        if call.name != "stock" || self.pending.is_some() {
            return Err(Failure::Policy);
        }
        self.pending = Some(call.id.clone());
        let available = match call.arguments["item"].as_str() {
            Some("纸") => 8,
            Some("墨") => return Err(Failure::Unresolved),
            Some("笔") => 4,
            _ => return Err(Failure::Policy),
        };
        self.context.messages.push(Message::Tool {
            id: call.id.clone(),
            content: available.to_string(),
            failed: false,
        });
        self.pending = None;
        Ok(Control::Continue)
    }
}

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for (index, item) in [(0, "纸"), (1, "墨"), (2, "笔")] {
            out.emit(Part::ToolStart {
                index,
                id: format!("check-{index}"),
                name: "stock".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index,
                fragment: json!({"item":item}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut context = Context::user("查一下纸、墨、笔的库存");
    context.tools.push(Tool {
        name: "stock".into(),
        description: "查询单项库存".into(),
        parameters: json!({"type":"object","properties":{"item":{"enum":["纸","墨","笔"]}},"required":["item"],"additionalProperties":false}),
    });
    let mut host = Inventory {
        context,
        pending: None,
    };
    let result = run(
        &mut host,
        Limits { turns: 2, tools: 3 },
        Cancellation::new(),
    )
    .await;
    let [
        Message::User(_),
        Message::Assistant(batch),
        Message::Tool {
            id,
            content,
            failed: false,
        },
    ] = host.context.messages.as_slice()
    else {
        return Err("未能确认第一项库存".into());
    };
    let expected = Report {
        turns: 1,
        tools: 2,
        exit: Exit::Failed(Failure::Unresolved),
    };
    let items = batch
        .calls
        .iter()
        .map(|call| (call.id.as_str(), call.arguments["item"].as_str()));
    if result != expected
        || !items.eq([
            ("check-0", Some("纸")),
            ("check-1", Some("墨")),
            ("check-2", Some("笔")),
        ])
        || id != "check-0"
        || content != "8"
        || host.pending.as_deref() != Some("check-1")
    {
        return Err("交付次数或结果与提案不一致".into());
    }
    println!("已确认纸的库存为 {content}。\n墨的查询结果未知。\n须向原执行方核实。\n笔尚未查询。");
    Ok(())
}
