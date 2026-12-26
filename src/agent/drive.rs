use super::*;
use std::collections::HashSet;

/// Drive a run until its terminal report. Signal cancellation and keep polling
/// so the host can reap active tools and commit their actual outcome.
pub async fn run(host: &mut dyn Host, limits: Limits, cancel: Cancellation) -> Report {
    let mut report = Report {
        turns: 0,
        tools: 0,
        exit: Exit::Budget,
    };
    report.exit = drive(host, limits, &cancel, &mut report)
        .await
        .unwrap_or_else(Exit::Failed);
    report
}

fn check(cancel: &Cancellation) -> Result<(), Failure> {
    if cancel.is_cancelled() {
        Err(Failure::Cancelled)
    } else {
        Ok(())
    }
}

async fn drive(
    host: &mut dyn Host,
    limits: Limits,
    cancel: &Cancellation,
    report: &mut Report,
) -> Result<Exit, Failure> {
    let mut seen = HashSet::new();
    for turn in 1..=limits.turns {
        check(cancel)?;
        let mut sample = host.prepare(turn).await?;
        check(cancel)?;
        for message in &sample.context.messages {
            if let ai::Message::Assistant(reply) = message {
                seen.extend(reply.calls.iter().map(|c| c.id.clone()));
            }
        }
        check(cancel)?;
        let local = sample.options.cancellation.child_token();
        check(&local)?;
        sample.options.cancellation = local.clone();
        report.turns = turn;
        let response = sample_until_cancelled(host, sample, cancel, &local).await;
        // Preserve confirmed errors even if a receipt observer signals cancellation.
        let reply = match response {
            Ok(reply) => reply,
            Err(ai::CallError::Truncated) => return Ok(Exit::Truncated),
            Err(ai::CallError::Cancelled) => return Err(Failure::Cancelled),
            Err(other) => return Err(Failure::Model(other)),
        };
        check(cancel)?;
        check(&local)?;
        if reply.calls.len() > usize::from(limits.tools - report.tools) {
            return Ok(Exit::Budget);
        }
        if reply.calls.iter().any(|c| !seen.insert(c.id.clone())) {
            return Err(Failure::Duplicate);
        }
        check(cancel)?;
        check(&local)?;
        host.commit(&reply).await?;
        match reply.stop {
            ai::Stop::Complete => return Ok(Exit::Complete),
            ai::Stop::Length => return Ok(Exit::Truncated),
            ai::Stop::ToolUse => {
                for call in &reply.calls {
                    check(cancel)?;
                    report.tools += 1;
                    // Do not race cancellation against an uncommitted external effect.
                    let result = host.execute(call, cancel).await?;
                    check(cancel)?;
                    if result == Control::Stop {
                        return Ok(Exit::Stopped);
                    }
                }
            }
        }
    }
    Ok(Exit::Budget)
}

// Cancel only our private child. Await the same call through AI cleanup.
async fn sample_until_cancelled(
    host: &mut dyn Host,
    sample: Sample,
    run: &Cancellation,
    local: &Cancellation,
) -> Result<ai::Reply, ai::CallError> {
    let task = sample_once(host, sample);
    tokio::pin!(task);
    tokio::select! {
        biased;
        _ = run.cancelled() => {
            local.cancel();
            task.await
        },
        result = &mut task => result,
    }
}

async fn sample_once(host: &mut dyn Host, s: Sample) -> Result<ai::Reply, ai::CallError> {
    if !s.model.capabilities().stream {
        return ai::complete(&s.model, s.context, s.options).await;
    }
    let mut events = ai::stream(&s.model, s.context, s.options).await?;
    while let Some(event) = events.next().await {
        host.display(event);
    }
    events.finish().await
}
