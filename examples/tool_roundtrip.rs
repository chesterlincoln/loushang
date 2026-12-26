//! 离线模拟一次读取。实际应用应在提交后续请求前独立保存结果。
use loushang::ai::*;
use serde_json::{Value, json};

struct Reader(usize);

#[async_trait::async_trait]
impl Adapter for Reader {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::ToolStart {
            index: 0,
            id: "pages".into(),
            name: "read".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: json!({"v": vec![0; self.0]}).to_string(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

async fn inspect(model: &Model, count: usize) -> Result<(), CallError> {
    let mut history = Context::user("读取这些页");
    history.tools.push(Tool {
        name: "read".into(),
        description: "读取页码列表".into(),
        parameters: json!({"type": "object"}),
    });
    let options = CallOptions::with_adapter(Reader(count));
    // 本例的首轮输入固定且很小，模拟适配器只改变回复大小。
    // 真实请求还可能在本地检查或编码时触发 Limit，须结合调用记录判断。
    let reply = match complete(model, history.clone(), options).await {
        Err(CallError::Limit) => {
            println!("{count} 首轮回复超限，未获得可执行的完整调用");
            return Ok(());
        }
        other => other?,
    };
    let [call] = reply.calls.as_slice() else {
        return Err(CallError::Protocol);
    };
    if reply.stop != Stop::ToolUse || call.name != "read" {
        return Err(CallError::Protocol);
    }
    let result = Message::Tool {
        id: call.id.clone(),
        content: "已完成模拟读取".into(),
        failed: false,
    };
    history.messages.extend([reply.into(), result]);

    let next = Request {
        model,
        context: &history,
        generation: &Generation::default(),
        streaming: false,
        schema: None,
    };
    match next.preflight() {
        Ok(()) => println!("{count} 本地检查通过，尚未提交下一轮"),
        Err(CallError::Limit) => println!("{count} 下一轮输入超限，保留配对和结果，不再读取"),
        Err(e) => return Err(e),
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    for n in [65531, 65532, 65534, 65535] {
        inspect(model, n).await?;
    }
    Ok(())
}
