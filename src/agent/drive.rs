use super::monitor::Publisher;
use super::*;

use std::collections::HashSet;

/// Prepare a run and a read-only progress handle. Poll the future to completion,
/// even after signalling cancellation. Dropping a monitor has no control effect.
pub fn observe(
    host: &mut dyn Host,
    limits: Limits,
    cancel: Cancellation,
    entry: EntryPoint,
) -> (impl Future<Output = Report> + '_, RunMonitor) {
    let boundary = match entry {
        EntryPoint::Run => Boundary::Initial,
        EntryPoint::AfterReply => Boundary::AfterReply,
    };
    let (publisher, monitor) = Publisher::new();
    (start(host, limits, cancel, boundary, publisher), monitor)
}

/// Drive a run until its terminal report. Signal cancellation and keep polling
/// so the host can reap active tools and commit their actual outcome.
pub async fn run(host: &mut dyn Host, limits: Limits, cancel: Cancellation) -> Report {
    start(
        host,
        limits,
        cancel,
        Boundary::Initial,
        Publisher::default(),
    )
    .await
}

/// Resume only after a confirmed final assistant reply. Reconcile outstanding
/// effects first. With a positive budget and no new input this returns Complete
/// with zero turns. Use [run] instead if input is already committed and pending.
pub async fn continue_after_reply(
    host: &mut dyn Host,
    limits: Limits,
    cancel: Cancellation,
) -> Report {
    start(
        host,
        limits,
        cancel,
        Boundary::AfterReply,
        Publisher::default(),
    )
    .await
}

async fn start(
    host: &mut dyn Host,
    limits: Limits,
    cancel: Cancellation,
    boundary: Boundary,
    events: Publisher,
) -> Report {
    events.emit(Phase::Started);
    let mut report = Report {
        turns: 0,
        tools: 0,
        exit: Exit::Budget,
    };
    report.exit = drive(host, limits, &cancel, &mut report, boundary, &events)
        .await
        .unwrap_or_else(Exit::Failed);
    events.finish(report.exit.clone());
    report
}

fn check(cancel: &Cancellation) -> Result<(), Failure> {
    if cancel.is_cancelled() {
        Err(Failure::Cancelled)
    } else {
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum Boundary {
    Initial,
    AfterTools,
    AfterReply,
}

impl Boundary {
    async fn ready(
        self,
        host: &mut dyn Host,
        cancel: &Cancellation,
        events: &Publisher,
    ) -> Result<bool, Failure> {
        let notice = deliver(host, InputKind::Mailbox, cancel, events).await?;
        if matches!(self, Self::Initial) {
            return Ok(true);
        }
        // Check steering even when a notice arrived. Only an otherwise idle
        // run can take a follow-up, never an outstanding tool result.
        let steering = deliver(host, InputKind::Steering, cancel, events).await?;
        if matches!(self, Self::AfterTools) || notice || steering {
            return Ok(true);
        }
        deliver(host, InputKind::FollowUp, cancel, events).await
    }
}

async fn deliver(
    host: &mut dyn Host,
    kind: InputKind,
    cancel: &Cancellation,
    events: &Publisher,
) -> Result<bool, Failure> {
    check(cancel)?;
    let committed = host.accept_input(kind, cancel).await?;
    if committed {
        events.emit(Phase::InputCommitted(kind));
    }
    check(cancel)?;
    Ok(committed)
}

async fn drive(
    host: &mut dyn Host,
    limits: Limits,
    cancel: &Cancellation,
    report: &mut Report,
    mut boundary: Boundary,
    events: &Publisher,
) -> Result<Exit, Failure> {
    let mut seen = HashSet::new();
    for turn in 1..=limits.turns {
        if !boundary.ready(host, cancel, events).await? {
            return Ok(Exit::Complete);
        }
        events.emit(Phase::Preparing);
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
        events.counted(Phase::Sampling, report);
        let response = sample_until_cancelled(host, sample, cancel, &local, events).await;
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
        events.emit(Phase::ReplyCommitted(reply.stop));
        match reply.stop {
            ai::Stop::Complete => {
                if turn == limits.turns || cancel.is_cancelled() {
                    return Ok(Exit::Complete);
                }
                boundary = Boundary::AfterReply;
            }
            ai::Stop::Length => return Ok(Exit::Truncated),
            ai::Stop::ToolUse => {
                boundary = Boundary::AfterTools;
                for call in &reply.calls {
                    check(cancel)?;
                    report.tools += 1;
                    // Do not race cancellation against an uncommitted external effect.
                    events.counted(Phase::ToolDispatched, report);
                    let result = host.execute(call, cancel).await;
                    events.emit(Phase::ToolReturned(result.clone()));
                    let result = result?;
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
    progress: &Publisher,
) -> Result<ai::Reply, ai::CallError> {
    let task = sample_once(host, sample, progress);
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

async fn sample_once(
    host: &mut dyn Host,
    s: Sample,
    progress: &Publisher,
) -> Result<ai::Reply, ai::CallError> {
    if !s.model.capabilities().stream {
        return ai::complete(&s.model, s.context, s.options).await;
    }
    let mut events = ai::stream(&s.model, s.context, s.options).await?;
    while let Some(event) = events.next().await {
        progress.emit(Phase::Preview);
        host.display(event);
    }
    events.finish().await
}
