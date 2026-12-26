//! 用归一化事件演示同一调用方如何处理 Chat 和 Messages 的终止结果。
//! 本地适配器只演示消费方式，不经过厂商服务或 HTTP 解码。
use loushang::ai::*;
use serde_json::Value;

struct Local(Option<Stop>);
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if matches!(self.0, None | Some(Stop::ToolUse)) {
            out.emit(Part::ToolStart {
                index: 0,
                id: "a".into(),
                name: "read".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: if self.0.is_some() { "{}" } else { "{" }.into(),
            })
            .await?;
            return out
                .emit(Part::End(self.0.ok_or(CallError::Protocol)?))
                .await;
        }
        out.emit(Part::Text("需要核实的结论".into())).await?;
        out.emit(Part::End(self.0.ok_or(CallError::Protocol)?))
            .await
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    for model in ["deepseek:deepseek-v4-pro", "minimax:MiniMax-M3"] {
        let model = catalog.resolve(model)?;
        for stop in [
            Some(Stop::Complete),
            Some(Stop::Length),
            Some(Stop::ToolUse),
            None,
        ] {
            let mut context = Context::user("概括结果");
            context.tools.push(Tool {
                name: "read".into(),
                description: "读取报告".into(),
                parameters: serde_json::json!({"type":"object"}),
            });
            let mut pending =
                stream(model, context, CallOptions::with_adapter(Local(stop))).await?;
            while let Some(event) = pending.next().await {
                if let Event::ToolStarted { .. } = event {
                    println!("收到候选工具，等待最终结果");
                }
            }
            let reply = match pending.finish().await {
                Ok(answer) => answer,
                Err(CallError::Protocol) => {
                    println!("协议错误，丢弃候选工具与参数");
                    continue;
                }
                Err(other) => return Err(other.into()),
            };
            match reply.stop {
                Stop::Complete => println!("{:?} 完整回答，等待核验", model.protocol()),
                Stop::Length => println!("{:?} 已截断，重新安排输出预算", model.protocol()),
                Stop::ToolUse => {
                    for proposal in reply.calls {
                        println!("提交审批 {}", proposal.name);
                    }
                }
                _ => println!("尚不能确认完整回答"),
            }
        }
    }
    Ok(())
}
