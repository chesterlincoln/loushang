//! Two-turn probe using an in-memory host and a scripted AI adapter.
use super::*;
pub async fn run(host: &mut dyn Host, limits: Limits, cancel: Cancellation) -> Report {
    let mut report = Report {
        turns: 0,
        tools: 0,
        exit: Exit::Budget,
    };
    report.exit = async {
        for turn in 1..=limits.turns.min(2) {
            if cancel.is_cancelled() {
                return Err(Failure::Cancelled);
            }
            let mut sample = host.prepare(turn).await?;
            report.turns = turn;
            sample.options.cancellation = cancel.child_token();
            let reply = ai::complete(&sample.model, sample.context, sample.options)
                .await
                .map_err(Failure::Model)?;
            if reply.calls.len() > usize::from(limits.tools - report.tools) {
                return Ok(Exit::Budget);
            }
            host.commit(&reply).await?;
            match reply.stop {
                ai::Stop::Complete => return Ok(Exit::Complete),
                ai::Stop::Length => return Ok(Exit::Truncated),
                ai::Stop::ToolUse => {
                    for call in &reply.calls {
                        if cancel.is_cancelled() {
                            return Err(Failure::Cancelled);
                        }
                        report.tools += 1;
                        if host.execute(call, &cancel).await? == Control::Stop {
                            return Ok(Exit::Stopped);
                        }
                    }
                }
            }
        }
        Ok(Exit::Budget)
    }
    .await
    .unwrap_or_else(Exit::Failed);
    report
}
