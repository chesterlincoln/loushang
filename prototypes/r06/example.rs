//! 四次独立的本机试验。不会读取文件、审批或执行工具。
use loushang::ai::*;
use receive_lab::{fixture, for_review};
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut output = io::stdout().lock();
    for (case, label) in [
        ("misplaced", "标注错位"),
        ("half", "缺半批"),
        ("broken", "断流"),
        ("ok", "完整回复"),
    ] {
        let (model, ctx, options) = fixture(Protocol::OpenAiResponses, case)?;
        let mut pending = stream(&model, ctx, options).await?;
        let mut candidates = 0;
        while let Some(event) = pending.next().await {
            if matches!(event, Event::ToolStarted { .. }) {
                candidates += 1;
            }
        }
        let result = pending.finish().await;
        let batch = for_review(&result);
        let action = match &result {
            Err(CallError::Protocol) => "协议错误，丢弃预览",
            Err(CallError::OutcomeUnknown) => "送达不明，先查原请求",
            Err(error) => return Err(error.clone().into()),
            Ok(_) if !batch.is_empty() => "整批待审批，尚未执行",
            Ok(_) => return Err("未收到预期的工具批次".into()),
        };
        writeln!(
            output,
            "本地 {label} 预览 {candidates} 项，待审 {} 项",
            batch.len()
        )?;
        writeln!(output, "  {action}")?;
    }
    Ok(output.flush()?)
}
