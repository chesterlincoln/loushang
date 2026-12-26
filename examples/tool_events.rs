//! 跟踪一个不会执行工具的本地提案。真实调用也只认最终结果。
//! 示例只展示虚构 ID。真实调用只在获授权的界面展示，避免记录原始事件。
use loushang::ai::*;
use serde_json::{Value, json};
use std::collections::HashMap;

struct Fixture;
#[async_trait::async_trait]
impl Adapter for Fixture {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        for (index, id) in [(7, "b"), (2, "a")] {
            out.emit(Part::ToolStart {
                index,
                id: id.into(),
                name: "read".into(),
            })
            .await?;
        }
        for (index, file) in [(2, "README.md"), (7, "Cargo.toml")] {
            out.emit(Part::Arguments {
                index,
                fragment: json!({"file":file}).to_string(),
            })
            .await?;
        }
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let mut ctx = Context::user("查看说明与依赖");
    ctx.tools.push(Tool{name:"read".into(),description:"读取文件".into(),
        parameters:json!({"type":"object","required":["file"],"properties":{"file":{"type":"string"}}})});
    let mut reply = stream(
        catalog.resolve("lab/writer")?,
        ctx,
        CallOptions::with_adapter(Fixture),
    )
    .await?;
    let mut pending = HashMap::new();
    while let Some(event) = reply.next().await {
        match event {
            Event::ToolStarted { index, id, name } => {
                println!("候选 {id:?} 正在生成 {name} 参数");
                pending.insert(index, id);
            }
            Event::ToolFragment { index, arguments } => {
                if let Some(id) = pending.get(&index) {
                    println!("候选 {id:?} 收到 {} 字节", arguments.len());
                }
            }
            _ => {}
        }
    }
    let confirmed = reply.finish().await?;
    if confirmed.stop == Stop::ToolUse {
        for call in confirmed.calls {
            println!("提案 {:?} 已完整，等待审批，尚未执行", call.id);
        }
    }
    Ok(())
}
