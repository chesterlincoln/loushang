//! 用离线适配器重现已展示部分文字时的四种结局，不访问外部模型。
use loushang::ai::*;
use serde_json::Value;
struct Receipt(Result<Stop, CallError>);
#[async_trait::async_trait]
impl Adapter for Receipt {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("已定位".into())).await?;
        out.emit(Part::Usage(Usage {
            output: Some(3),
            ..Usage::default()
        }))
        .await?;
        if self.0 == Ok(Stop::ToolUse) {
            out.emit(Part::ToolStart {
                index: 1,
                id: "candidate".into(),
                name: "inspect".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 1,
                fragment: "{}".into(),
            })
            .await?;
        }
        out.emit(Part::End(self.0.clone()?)).await
    }
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("dashscope:qwen4-max")?;
    for receipt in [
        Ok(Stop::Complete),
        Ok(Stop::Length),
        Ok(Stop::ToolUse),
        Err(CallError::Protocol),
    ] {
        let mut ctx = Context::user("定位成功了吗？");
        ctx.tools.push(Tool {
            name: "inspect".into(),
            description: "检查".into(),
            parameters: serde_json::json!({"type":"object"}),
        });
        let mut reply = stream(model, ctx, CallOptions::with_adapter(Receipt(receipt))).await?;
        let monitor = reply.monitor();
        while let Some(event) = reply.next().await {
            if let Event::Text(s) = event {
                println!("临时预览 {s:?}");
            }
        }
        match reply.finish().await {
            Ok(answer) if answer.stop == Stop::Complete => {
                println!("完整回答 {:?}，仍需核查", answer.text)
            }
            Ok(answer) if answer.stop == Stop::Length => println!("回答截断，仅保留预览"),
            Ok(answer) if answer.stop == Stop::ToolUse => println!(
                "仅把 {} 项完整提案交给审批，不能直接执行",
                answer.calls.len()
            ),
            Ok(_) => println!("需继续处理，不能作为最终回答"),
            Err(CallError::Protocol) => println!("响应不一致，丢弃提案"),
            Err(err) => return Err(err.into()),
        }
        println!("已确认的输出用量 {:?}", monitor.snapshot().usage.output);
    }
    Ok(())
}
