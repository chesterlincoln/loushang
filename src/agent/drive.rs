use super::monitor::Publisher;
use super::*;

use std::{collections::HashSet, ops::ControlFlow};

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
/// Start with a committed input or a reconciled batch awaiting an answer.
/// Before another drive, account for this [Report] and check the host's
/// records for unresolved results and unissued calls. A new drive only sees
/// identifiers present in its own prepared history and admitted replies.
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
/// effects first. With positive budget, no outstanding work and no new input,
/// an uncancelled run returns Complete with zero turns. Pending work may
/// require waiting, fail or trigger more sampling after input delivery.
/// Use [run] instead if input is already committed and pending.
/// With another turn available, current-task notices and corrections take
/// precedence over follow-ups. A last-turn reply can leave inputs queued.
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
    if let Some(work) = host.pending_work() {
        report.exit = pending_exit(
            report.exit,
            report.turns == limits.turns,
            cancel.is_cancelled(),
        );
        // Never race this callback against cancellation. It is responsible
        // for the entire turn, including calls abandoned mid-batch.
        events.emit(Phase::Settling);
        if let Err(failure) = work.settle(&report, &cancel).await {
            report.exit = Exit::Failed(failure);
        }
    }
    events.finish(report.exit.clone());
    report
}

// A committed text reply can finish the model step while a command
// still needs delivery or cleanup. Preserve earlier failures and stops.
fn pending_exit(exit: Exit, exhausted: bool, cancelled: bool) -> Exit {
    match exit {
        Exit::Complete if cancelled => Exit::Failed(Failure::Cancelled),
        Exit::Complete if exhausted => Exit::Budget,
        // The host reported no pending work at the preceding idle check.
        Exit::Complete => Exit::Failed(Failure::Unresolved),
        prior => prior,
    }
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
        let awakened = self.wait_if_pending(host, cancel, events).await?;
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
        // A stale or invalid wake never authorizes a new task or another poll.
        if awakened {
            return Err(Failure::Unresolved);
        }
        deliver(host, InputKind::FollowUp, cancel, events).await
    }

    async fn wait_if_pending(
        self,
        host: &mut dyn Host,
        cancel: &Cancellation,
        events: &Publisher,
    ) -> Result<bool, Failure> {
        // Only a proposed end waits here. A complete batch of receipts can
        // be sampled while the underlying commands are still running.
        if matches!(self, Self::AfterReply)
            && let Some(work) = host.pending_work()
        {
            check(cancel)?;
            events.emit(Phase::Waiting);
            work.wait(cancel).await?;
            Ok(true)
        } else {
            Ok(false)
        }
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
        let reply =
            match sample_and_commit(host, turn, limits, report, cancel, events, &mut seen).await {
                Ok(reply) => reply,
                Err(exit) => return Ok(exit),
            };
        match advance(host, reply, limits, report, cancel, events).await? {
            ControlFlow::Break(exit) => return Ok(exit),
            ControlFlow::Continue(next) => boundary = next,
        }
    }
    Ok(Exit::Budget)
}

async fn sample_and_commit(
    host: &mut dyn Host,
    turn: u16,
    limits: Limits,
    report: &mut Report,
    cancel: &Cancellation,
    events: &Publisher,
    seen: &mut HashSet<String>,
) -> Result<ai::Reply, Exit> {
    events.emit(Phase::Preparing);
    let sample = host.prepare(turn).await.map_err(Exit::Failed)?;
    let (sample, local) = admit(host, sample, cancel, seen).map_err(Exit::Failed)?;
    report.turns = turn;
    events.counted(Phase::Sampling, report);
    let reply = sample_until_cancelled(host, sample, cancel, &local, events)
        .await
        .map_err(model_exit)?;
    validate(&reply, limits.tools - report.tools, seen, cancel, &local)?;
    host.commit(&reply).await.map_err(Exit::Failed)?;
    events.emit(Phase::ReplyCommitted(reply.stop));
    Ok(reply)
}

fn admit(
    host: &mut dyn Host,
    mut sample: Sample,
    cancel: &Cancellation,
    seen: &mut HashSet<String>,
) -> Result<(Sample, Cancellation), Failure> {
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
    host.admit_sample()?;
    check(cancel)?;
    check(&local)?;
    Ok((sample, local))
}

// Preserve confirmed errors even if a receipt observer signals cancellation.
fn model_exit(error: ai::CallError) -> Exit {
    match error {
        ai::CallError::Truncated => Exit::Truncated,
        ai::CallError::Cancelled => Exit::Failed(Failure::Cancelled),
        other => Exit::Failed(Failure::Model(other)),
    }
}

fn validate(
    reply: &ai::Reply,
    remaining: u16,
    seen: &mut HashSet<String>,
    cancel: &Cancellation,
    local: &Cancellation,
) -> Result<(), Exit> {
    check(cancel).map_err(Exit::Failed)?;
    check(local).map_err(Exit::Failed)?;
    if reply.calls.len() > usize::from(remaining) {
        return Err(Exit::Budget);
    }
    if reply.calls.iter().any(|c| !seen.insert(c.id.clone())) {
        return Err(Exit::Failed(Failure::Duplicate));
    }
    check(cancel).map_err(Exit::Failed)?;
    check(local).map_err(Exit::Failed)
}

async fn advance(
    host: &mut dyn Host,
    reply: ai::Reply,
    limits: Limits,
    report: &mut Report,
    cancel: &Cancellation,
    events: &Publisher,
) -> Result<ControlFlow<Exit, Boundary>, Failure> {
    use std::ops::ControlFlow::{Break, Continue};
    match reply.stop {
        ai::Stop::Complete if report.turns == limits.turns || cancel.is_cancelled() => {
            Ok(Break(Exit::Complete))
        }
        ai::Stop::Complete => Ok(Continue(Boundary::AfterReply)),
        ai::Stop::Length => Ok(Break(Exit::Truncated)),
        ai::Stop::ToolUse => {
            for call in &reply.calls {
                if dispatch(host, call, report, cancel, events).await? == Control::Stop {
                    return Ok(Break(Exit::Stopped));
                }
            }
            Ok(Continue(Boundary::AfterTools))
        }
    }
}

async fn dispatch(
    host: &mut dyn Host,
    call: &ai::ToolCall,
    report: &mut Report,
    cancel: &Cancellation,
    events: &Publisher,
) -> Result<Control, Failure> {
    check(cancel)?;
    report.tools += 1;
    // Do not race cancellation against an uncommitted external effect.
    events.counted(Phase::ToolDispatched, report);
    let result = host.execute(call, cancel).await;
    events.emit(Phase::ToolReturned(result.clone()));
    let result = result?;
    check(cancel)?;
    Ok(result)
}

// Cancel only our private child. Await the same call through AI cleanup.
async fn sample_until_cancelled(
    host: &mut dyn Host,
    sample: Sample,
    run: &Cancellation,
    local: &Cancellation,
    progress: &Publisher,
) -> Result<ai::Reply, ai::CallError> {
    use std::{future::poll_fn, pin::pin};

    let mut cancelled = pin!(run.cancelled());
    let mut task = pin!(sample_once(host, sample, progress));
    // A budget-aware selector could yield before the SDK's first poll.
    // Poll each future at most once per driver poll. Once stopped, only reap the call.
    poll_fn(|cx| {
        if !local.is_cancelled() && cancelled.as_mut().poll(cx).is_ready() {
            local.cancel();
        }
        task.as_mut().poll(cx)
    })
    .await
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_work_disallows_a_false_complete() {
        assert_eq!(
            pending_exit(Exit::Complete, false, false),
            Exit::Failed(Failure::Unresolved)
        );
        assert_eq!(pending_exit(Exit::Complete, true, false), Exit::Budget);
        assert_eq!(
            pending_exit(Exit::Complete, true, true),
            Exit::Failed(Failure::Cancelled)
        );
    }

    #[test]
    fn pending_work_keeps_non_completion_causes() {
        for prior in [
            Exit::Failed(Failure::Storage),
            Exit::Truncated,
            Exit::Stopped,
            Exit::Budget,
        ] {
            assert_eq!(pending_exit(prior.clone(), true, true), prior);
        }
    }
}
