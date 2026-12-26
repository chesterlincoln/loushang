use super::*;
use std::{cell::RefCell, collections::BTreeMap};

// 只在临时内存中校验历史能否由原协议产生。此处回放的是过去登记的事实，
// 完全不触达生产者或原库，也不把这些结果交给 audit 当原证。
#[derive(Default)]
pub(super) struct Recorded {
    reports: RefCell<BTreeMap<(Origin, u64), Proof>>,
    current: RefCell<Option<Artifact>>,
    cert: RefCell<Option<Certificate>>,
}
impl Reader for Recorded {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        self.reports
            .borrow()
            .get(&(s.origin.clone(), s.position))
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        self.current.borrow().clone().ok_or(Issue::Missing)
    }
}
impl Supervisor for Recorded {
    fn certify(&self, _: &Receipt, _: &Command) -> Result<Certificate, Issue> {
        self.cert.borrow().clone().ok_or(Issue::Missing)
    }
}
fn event_at(entries: &[Entry], n: u64) -> Result<&Entry, Fault> {
    entries.get(usize::try_from(n).map_err(|_| Bad)?).ok_or(Bad)
}
pub(super) fn apply(
    ledger: &mut Ledger,
    head: &Receipt,
    src: &Evidence<Recorded>,
    body: Body,
) -> Result<Receipt, Fault> {
    let all = ledger.history(head.work()).map_err(|_| Bad)?;
    let at = |n| event_at(all, n).map(|e| e.receipt().clone());
    let work = head.work().clone();
    Ok(match body {
        Body::Accept(..) => return Err(Bad),
        Body::Step(..) | Body::Plan(..) => head.clone(), // 由后续 Close 一并核实
        Body::Link(operation, step, store, session, branch, position, version) => ledger
            .link(
                head,
                Link {
                    operation,
                    step,
                    source: Source {
                        work,
                        origin: Origin {
                            store,
                            session,
                            branch,
                        },
                        position,
                        version,
                    },
                },
            )
            .map_err(|_| Bad)?,
        Body::Attempt(operation, step, actor, effect, subject) => {
            let a = Attempt {
                operation,
                step,
                actor,
                effect,
                subject: subject.map(at).transpose()?,
            };
            ledger.attempt(head, a, src).map_err(|_| Bad)?
        }
        Body::Report(operation, a, l, f) => {
            let attempt = at(a)?;
            let link = at(l)?;
            let Event::Attempted(intent) = event_at(all, a)?.event() else {
                return Err(Bad);
            };
            let Event::Linked(handoff) = event_at(all, l)?.event() else {
                return Err(Bad);
            };
            let finding = match f {
                ResultRow::Execution => Finding::Failed(Failure::Execution),
                ResultRow::Input => Finding::Failed(Failure::Input),
                ResultRow::Produced(id, version) => Finding::Produced(Artifact { id, version }),
                ResultRow::Checked(id, version, passed) => Finding::Checked {
                    artifact: Artifact { id, version },
                    verdict: if passed {
                        Verdict::Passed
                    } else {
                        Verdict::Rejected
                    },
                },
                ResultRow::Stopped(n, dispatched) => Finding::Stopped {
                    cancel: at(n)?,
                    dispatched,
                },
            };
            if let Finding::Produced(x) = &finding {
                src.reader().current.replace(Some(x.clone()));
            }
            let source = handoff.source.clone();
            src.reader().reports.borrow_mut().insert(
                (source.origin.clone(), source.position),
                Proof {
                    source,
                    attempt: attempt.clone(),
                    actor: intent.actor.clone(),
                    effect: intent.effect.clone(),
                    subject: intent.subject.clone(),
                    finding,
                },
            );
            ledger
                .report(
                    head,
                    Report {
                        operation,
                        attempt,
                        link,
                    },
                    src,
                )
                .map_err(|_| Bad)?
        }
        Body::Control(operation, actor, action, cert, _) => {
            let action = match action {
                Request::Start => Action::Start,
                Request::Pause => Action::Pause,
                Request::Resume => Action::Resume,
                Request::Dispatch(n) => Action::Dispatch(at(n)?),
                Request::Cancel => Action::Cancel,
                Request::Close => Action::Close,
            };
            let c = Command {
                operation,
                actor,
                action,
            };
            let proof = if let Some((n, id, d)) = cert {
                let decision = match d {
                    DecisionRow::Ready => Decision::Ready,
                    DecisionRow::Settled => Decision::Settled,
                    DecisionRow::Cancelled => Decision::CancelSettled,
                    DecisionRow::Failed => Decision::CancelFailed,
                };
                Some(Certificate {
                    head: at(n)?,
                    id,
                    decision,
                    command: c.clone(),
                })
            } else {
                None
            };
            src.reader().cert.replace(proof);
            let Change::Applied(r) = ledger.control(head, c, src).map_err(|_| Bad)? else {
                return Err(Bad);
            };
            r
        }
    })
}
