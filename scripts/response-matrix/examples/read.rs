//! 仅连接本机试验服务。预览只显示数量，不读取文件或执行工具。
use loushang::ai::*;
use receive_lab::*;
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut output = io::stdout().lock();
    for api in PROTOCOLS {
        for case in [
            "text",
            "wrong",
            "length",
            "eof",
            "broken",
            "tool",
            "half",
            "misplaced",
            "batch",
        ] {
            if case == "misplaced" && api != Protocol::OpenAiResponses {
                continue;
            }
            report(api, case, &mut output).await?;
        }
    }
    Ok(output.flush()?)
}

async fn report(
    api: Protocol,
    case: &str,
    output: &mut impl Write,
) -> Result<(), Box<dyn std::error::Error>> {
    let (model, ctx, opts) = fixture(api, case)?;
    let mut pending = stream(&model, ctx, opts).await?;
    let mut previews = 0;
    while let Some(event) = pending.next().await {
        if matches!(event, Event::ToolStarted { .. }) {
            previews += 1;
        }
    }
    let answer = pending.finish().await;
    let batch = for_review(&answer);
    writeln!(output, "{api} {case}")?;
    writeln!(output, "  预览 {previews} 项，待审 {} 项", batch.len())?;
    writeln!(output, "  {}", action(&answer)?)?;
    Ok(())
}

fn action(answer: &Result<Reply, CallError>) -> Result<&'static str, CallError> {
    match answer {
        Ok(r) if r.stop == Stop::Complete => Ok("核验正文"),
        Ok(r) if r.stop == Stop::Length => Ok("丢弃候选，调整预算"),
        Ok(_) if !for_review(answer).is_empty() => Ok("整批待审批，尚未执行"),
        Err(CallError::OutcomeUnknown) => Ok("待查原请求，勿重发"),
        Err(CallError::Protocol) => Ok("丢弃候选，检查协议或参数"),
        Err(e) => Err(e.clone()),
        _ => Err(CallError::Protocol),
    }
}
