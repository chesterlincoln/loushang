//! 同版 v1 工作帧。分行有界，每条事件都保留原位置。
//! 同一帧的工作和来源名单取自零号。跨记录关联只编码在本工作内的序号。
use super::*;
use crate::harnesswork::lifecycle::*;
use Fault::{Corrupt, InvalidHistory as Bad};
use serde::{Deserialize, Serialize};
mod replay;

#[derive(Serialize, Deserialize)]
struct Header([u8; 16], String, String, String);
#[derive(Serialize, Deserialize)]
struct Row(u64, Body);
#[derive(Serialize, Deserialize)]
enum Body {
    Accept(
        String,
        String,
        u64,
        String,
        String,
        u64,
        String,
        Vec<(String, String)>,
        Vec<(String, String, String)>,
    ),
    Link(String, String, String, String, String, u64, String),
    Attempt(String, String, String, String, Option<u64>),
    Report(String, u64, u64, ResultRow),
    Control(
        String,
        String,
        Request,
        Option<(u64, String, DecisionRow)>,
        Option<End>,
    ),
    Step(String, Option<u64>),
    Plan(End),
}
#[derive(Serialize, Deserialize)]
enum ResultRow {
    Execution,
    Input,
    Produced(String, String),
    Checked(String, String, bool),
    Stopped(u64, bool),
}
#[derive(Serialize, Deserialize)]
enum Request {
    Start,
    Pause,
    Resume,
    Dispatch(u64),
    Cancel,
    Close,
}
#[derive(Serialize, Deserialize)]
enum DecisionRow {
    Ready,
    Settled,
    Cancelled,
    Failed,
}
#[derive(Serialize, Deserialize)]
enum End {
    Completed,
    Failed,
    Cancelled,
}
fn end(x: Outcome) -> End {
    match x {
        Outcome::Completed => End::Completed,
        Outcome::Failed => End::Failed,
        Outcome::Cancelled => End::Cancelled,
    }
}
fn pack(e: &Entry) -> Row {
    use Body::*;
    let body = match e.event() {
        Event::Accepted(a) => Accept(
            a.operation.clone(),
            a.target.clone(),
            a.revision,
            a.batch.clone(),
            a.method.clone(),
            a.method_revision,
            a.binding.clone(),
            a.steps
                .iter()
                .map(|s| (s.id.clone(), s.role.clone()))
                .collect(),
            a.origins
                .iter()
                .map(|o| (o.store.clone(), o.session.clone(), o.branch.clone()))
                .collect(),
        ),
        Event::Linked(l) => {
            let o = &l.source.origin;
            Link(
                l.operation.clone(),
                l.step.clone(),
                o.store.clone(),
                o.session.clone(),
                o.branch.clone(),
                l.source.position,
                l.source.version.clone(),
            )
        }
        Event::Attempted(a) => Attempt(
            a.operation.clone(),
            a.step.clone(),
            a.actor.clone(),
            a.effect.clone(),
            a.subject.as_ref().map(Receipt::sequence),
        ),
        Event::Reported(r, f) => Report(
            r.operation.clone(),
            r.attempt.sequence(),
            r.link.sequence(),
            match f {
                Finding::Stopped { cancel, dispatched } => {
                    ResultRow::Stopped(cancel.sequence(), *dispatched)
                }
                Finding::Produced(a) => ResultRow::Produced(a.id.clone(), a.version.clone()),
                Finding::Checked {
                    artifact: a,
                    verdict,
                } => {
                    ResultRow::Checked(a.id.clone(), a.version.clone(), *verdict == Verdict::Passed)
                }
                Finding::Failed(Failure::Input) => ResultRow::Input,
                Finding::Failed(Failure::Execution) => ResultRow::Execution,
            },
        ),
        Event::Controlled(c) => {
            let action = match &c.command.action {
                Action::Start => Request::Start,
                Action::Pause => Request::Pause,
                Action::Resume => Request::Resume,
                Action::Dispatch(r) => Request::Dispatch(r.sequence()),
                Action::Cancel => Request::Cancel,
                Action::Close => Request::Close,
            };
            let certificate = c.certificate.as_ref().map(|v| {
                (
                    v.head.sequence(),
                    v.id.clone(),
                    match v.decision {
                        Decision::Ready => DecisionRow::Ready,
                        Decision::Settled => DecisionRow::Settled,
                        Decision::CancelSettled => DecisionRow::Cancelled,
                        Decision::CancelFailed => DecisionRow::Failed,
                    },
                )
            });
            Control(
                c.command.operation.clone(),
                c.command.actor.clone(),
                action,
                certificate,
                c.outcome.map(end),
            )
        }
        Event::StepClosed { step, report } => {
            Step(step.clone(), report.as_ref().map(Receipt::sequence))
        }
        Event::PlanClosed(x) => Plan(end(*x)),
    };
    Row(e.receipt().sequence(), body)
}

fn push(out: &mut Vec<u8>, value: &impl Serialize) -> Result<(), Fault> {
    serde_json::to_writer(&mut *out, value).map_err(|_| Bad)?;
    out.push(b'\n');
    if out.len() > MAX_BYTES {
        return Err(Fault::Capacity);
    }
    Ok(())
}
pub(super) fn encode(ledger: [u8; 16], history: &[Entry]) -> Result<Vec<u8>, Fault> {
    let w = history.first().ok_or(Bad)?.receipt().work();
    let mut bytes = b"HW1\n".to_vec();
    push(
        &mut bytes,
        &Header(
            ledger,
            w.scope.product.clone(),
            w.scope.workspace.clone(),
            w.id.clone(),
        ),
    )?;
    append_entries(&mut bytes, history)?;
    Ok(bytes)
}

fn append_entries(out: &mut Vec<u8>, entries: &[Entry]) -> Result<(), Fault> {
    for e in entries {
        push(out, &pack(e))?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub(in crate::harnesswork) fn suffix(entries: &[Entry]) -> Result<Vec<u8>, Fault> {
    let mut bytes = Vec::new();
    append_entries(&mut bytes, entries)?;
    Ok(bytes)
}

fn parse<T: serde::de::DeserializeOwned + Serialize>(line: &[u8], max: usize) -> Result<T, Fault> {
    if line.len() > max {
        return Err(Fault::Capacity);
    }
    let v: T = serde_json::from_slice(line).map_err(|_| Corrupt)?;
    if serde_json::to_vec(&v).map_err(|_| Corrupt)? != line {
        return Err(Corrupt);
    }
    Ok(v)
}
pub(super) fn decode(mark: &Mark, bytes: &[u8]) -> Result<Vec<Entry>, Fault> {
    let mut lines = bytes
        .strip_suffix(b"\n")
        .ok_or(Corrupt)?
        .split(|b| *b == b'\n');
    match lines.next() {
        Some(b"HW1") => {}
        Some(x) if x.starts_with(b"HW") => return Err(Fault::Unsupported),
        _ => return Err(Corrupt),
    }
    let Header(ledger, product, workspace, id) = parse(lines.next().ok_or(Corrupt)?, 1024)?;
    let work = WorkId {
        scope: Scope { product, workspace },
        id,
    };
    if ledger != mark.ledger || work != mark.work {
        return Err(Fault::Foreign);
    }
    let original = lines.clone();
    let count = lines.clone().count();
    if count > MAX_EVENTS {
        return Err(Fault::Capacity);
    }
    if count != mark.sequence as usize + 1 {
        return Err(Fault::Stale);
    }
    if lines.clone().any(|s| s.is_empty()) {
        return Err(Corrupt);
    }
    let Row(
        0,
        Body::Accept(
            operation,
            target,
            revision,
            batch,
            method,
            method_revision,
            binding,
            steps,
            origins,
        ),
    ) = parse(lines.next().ok_or(Bad)?, 131072)?
    else {
        return Err(Bad);
    };
    let mut book = Ledger::new(work.scope.clone()).map_err(|_| Bad)?;
    let mut head = book
        .accept(Admission {
            operation,
            target,
            revision,
            batch,
            method,
            method_revision,
            binding,
            work: work.clone(),
            steps: steps
                .into_iter()
                .map(|(id, role)| Step { id, role })
                .collect(),
            origins: origins
                .into_iter()
                .map(|(store, session, branch)| Origin {
                    store,
                    session,
                    branch,
                })
                .collect(),
        })
        .map_err(|_| Bad)?;
    let source = Evidence::new(replay::Recorded::default());
    for (i, line) in lines.enumerate() {
        let Row(n, body) = parse(line, 4096)?;
        if n != i as u64 + 1 {
            return Err(Bad);
        }
        head = replay::apply(&mut book, &head, &source, body)?;
    }
    // 对照原始行，尤其是 Close 的两条步骤、计划、证书与唯一终局。
    // 先销毁索引，再复用一个行缓冲，移动事件所有权而不复制全量历史。
    if head.sequence() != mark.sequence {
        return Err(Bad);
    }
    let all = book.into_replayed().ok_or(Bad)?;
    if all.len() != count {
        return Err(Bad);
    }
    let mut encoded = Vec::new();
    for (entry, expected) in all.iter().zip(original) {
        encoded.clear();
        serde_json::to_writer(&mut encoded, &pack(entry)).map_err(|_| Bad)?;
        if encoded != expected {
            return Err(Bad);
        }
    }
    Ok(all)
}
