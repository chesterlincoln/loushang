//! 离线手工提交一个已知的合成调用，实际产品用 Run::start 驱动模型。
use consumer::{Counter, Review, pending};
use loushang::{
    ai::Cancellation,
    harness::{Action, governance::Run},
};
use std::{
    io::{self, Write},
    time::Duration,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    for name in ["archive", "bookmark"] {
        for allow in [false, true] {
            let mut product = Counter::new(name);
            let (home, mut session, call) = pending(&product)?;
            let result = Run {
                session: &mut session,
                product: &mut product,
                ui: &mut Review(allow),
                approval_timeout: Duration::from_secs(15),
            }
            .handle(&call, &Cancellation::new())
            .await
            .map_err(|e| format!("调用失败 {e:?}"))?;
            session.apply(
                "end",
                Action::Finish {
                    success: !result.failed,
                    reason: result.content.clone(),
                },
            )?;
            drop(session);
            home.close()?;
            writeln!(
                io::stdout(),
                "{} {}，实际计数 {}",
                call.name,
                result.content,
                product.effects
            )?;
        }
    }
    Ok(io::stdout().flush()?)
}
