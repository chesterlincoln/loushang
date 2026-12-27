//! 仅连接试验服务。终止前收到的两个完整对象也可能都被丢弃。
use loushang::ai::*;
use receive_lab::*;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    for api in PROTOCOLS {
        for case in ["text", "wrong", "length", "eof", "broken", "tool"] {
            let (model, ctx, opts) = fixture(api, case)?;
            let answer = stream(&model, ctx, opts).await?.finish().await;
            let action = match &answer {
                Ok(r) if r.stop == Stop::Complete => "核验正文",
                Ok(r) if r.stop == Stop::Length => "丢弃候选，调整预算",
                Ok(_) if !for_review(&answer).is_empty() => "整批待审批，尚未执行",
                Err(CallError::OutcomeUnknown) => "待查原请求，勿重发",
                Err(CallError::Protocol) => "丢弃候选，检查协议或参数",
                Err(e) => return Err(e.clone().into()),
                _ => return Err("未知终态".into()),
            };
            println!("{api} {case} {action}");
        }
    }
    Ok(())
}
