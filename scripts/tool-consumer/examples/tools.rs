//! 用同一个宿主切换工具配置。拒绝也会结束本次请求。
use loushang::{ai::Cancellation, harness::Action};
use std::io::{self, Write};
use tool_consumer::{Inbox, begin, handle};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    for tool in ["archive", "bookmark"] {
        for allow in [false, true] {
            let mut inbox = Inbox::new(tool);
            let (dir, mut session, call) = begin(&inbox)?;
            let answer = handle(&mut session, &mut inbox, &call, allow, &Cancellation::new())
                .await
                .map_err(|failure| format!("工具调用停止 {failure:?}"))?;
            session.apply(
                "finish",
                Action::Finish {
                    success: !answer.failed,
                    reason: answer.content.clone(),
                },
            )?;
            drop(session);
            dir.close()?;
            writeln!(
                io::stdout(),
                "{} {}，实际记录 {} 次",
                call.name,
                answer.content,
                inbox.recorded.len()
            )?;
        }
    }
    Ok(io::stdout().flush()?)
}
