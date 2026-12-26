use loushang::harnesswork::{attempts::*, *};
use std::cell::RefCell;

#[derive(Default, Clone)]
struct Archive {
    decision: RefCell<Option<Result<Decision, Issue>>>,
    forged: RefCell<Option<Certificate>>,
    proofs: RefCell<Vec<Proof>>,
    substitute: RefCell<Option<Proof>>,
    issue: RefCell<Option<Issue>>,
    now: RefCell<Option<Artifact>>,
}
impl Reader for Archive {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        if let Some(error) = *self.issue.borrow() {
            return Err(error);
        }
        if let Some(p) = self.substitute.borrow().as_ref() {
            return Ok(p.clone());
        }
        self.proofs
            .borrow()
            .iter()
            .find(|p| &p.source == s)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        self.now.borrow().clone().ok_or(Issue::Missing)
    }
}
fn artifact(v: &str) -> Artifact {
    Artifact {
        id: "report".into(),
        version: v.into(),
    }
}
fn produced(v: &str) -> Finding {
    Finding::Produced(artifact(v))
}
fn checked(v: &str, verdict: Verdict) -> Finding {
    Finding::Checked {
        artifact: artifact(v),
        verdict,
    }
}
fn spec(name: &str) -> Admission {
    Admission {
        operation: format!("admit-{name}"),
        work: WorkId {
            scope: Scope {
                product: "analysis".into(),
                workspace: "one".into(),
            },
            id: name.into(),
        },
        target: "daily".into(),
        revision: 3,
        batch: name.into(),
        method: "audit".into(),
        method_revision: 2,
        binding: format!("binding-{name}"),
        steps: ["draft", "verify"]
            .map(|s| Step {
                id: s.into(),
                role: s.into(),
            })
            .to_vec(),
        origins: ["writing", "checking"]
            .map(|s| Origin {
                store: "records".into(),
                session: s.into(),
                branch: "main".into(),
            })
            .to_vec(),
    }
}
fn trial(n: usize, actor: &str, subject: Option<&Receipt>) -> Attempt {
    Attempt {
        operation: format!("try-{n}"),
        step: if subject.is_some() { "verify" } else { "draft" }.into(),
        actor: actor.into(),
        effect: format!("effect-{n}"),
        subject: subject.cloned(),
    }
}
struct Fixture {
    l: Ledger,
    head: Receipt,
    ev: Evidence<Archive>,
}
impl Fixture {
    fn new() -> Self {
        let a = spec("work");
        let mut l = Ledger::new(a.work.scope.clone()).unwrap();
        let head = l.accept(a).unwrap();
        Self {
            l,
            head,
            ev: Evidence::new(Archive::default()),
        }
    }
    fn inspect(&self) -> Result<Progress, Error> {
        self.l.inspect(&self.head, &self.ev)
    }
    fn attempt(&mut self, a: Attempt) -> Result<Receipt, Error> {
        self.l.attempt(&self.head, a, &self.ev)
    }
    fn link(&mut self, step: &str) -> Receipt {
        let position = self.head.sequence() + 1;
        let source = Source {
            work: self.head.work().clone(),
            origin: spec("work").origins[usize::from(step == "verify")].clone(),
            position,
            version: format!("record-{position}"),
        };
        self.head = self
            .l
            .link(
                &self.head,
                Link {
                    operation: format!("link-{position}"),
                    step: step.into(),
                    source,
                },
            )
            .unwrap();
        self.head.clone()
    }
    fn proof(&mut self, attempt: Receipt, a: Attempt, finding: Finding) -> (Report, Proof) {
        let link = self.link(&a.step);
        let source = View::replay(&link, self.l.history(link.work()).unwrap())
            .unwrap()
            .latest(&a.step)
            .unwrap()
            .source
            .clone();
        let r = Report {
            operation: format!("report-{}", link.sequence()),
            attempt: attempt.clone(),
            link,
        };
        let p = Proof {
            attempt,
            actor: a.actor,
            effect: a.effect,
            subject: a.subject,
            source,
            finding,
        };
        (r, p)
    }
    fn report(&mut self, r: &Report) -> Result<Receipt, Error> {
        self.l.report(&self.head, r.clone(), &self.ev)
    }
    fn view(&self) -> View<'_> {
        View::replay(&self.head, self.l.history(self.head.work()).unwrap()).unwrap()
    }
    fn change(&mut self, action: Action) -> Result<Receipt, Error> {
        let c = command(&format!("c-{}", self.head.sequence()), action);
        let log = self.l.history(self.head.work()).unwrap().to_vec();
        let before = self.head.clone();
        match self.l.control(&before, c.clone(), &self.ev) {
            Ok(Change::Applied(receipt)) => {
                assert_eq!(
                    self.l.control(&before, c, &self.ev),
                    Ok(Change::Recovered(receipt.clone()))
                );
                self.head = receipt.clone();
                Ok(receipt)
            }
            Err(e) => {
                assert_eq!(self.l.history(self.head.work()).unwrap(), log);
                assert!(self.l.find(&c.operation).is_none());
                Err(e)
            }
            _ => panic!("fresh operation"),
        }
    }
    fn start() -> Self {
        let mut f = Self::new();
        f.change(Action::Start).unwrap();
        f
    }
    fn record(&mut self, attempt: Receipt, a: Attempt, finding: Finding) -> Result<Receipt, Error> {
        let (r, p) = self.proof(attempt, a, finding);
        if let Finding::Produced(x) = &p.finding {
            self.ev.reader().now.replace(Some(x.clone()));
        }
        self.ev.reader().proofs.borrow_mut().push(p);
        self.head = self.report(&r)?;
        Ok(self.head.clone())
    }
    fn begin(&mut self, a: &Attempt) -> Receipt {
        let intent = self.attempt(a.clone()).unwrap();
        self.head = intent.clone();
        self.change(Action::Dispatch(intent.clone())).unwrap();
        intent
    }
    fn settle(&mut self, a: Attempt, f: Finding) -> Receipt {
        let intent = self.begin(&a);
        self.record(intent, a, f).unwrap()
    }
    fn decision(&self, d: Result<Decision, Issue>) {
        self.ev.reader().decision.replace(Some(d));
    }
    fn close(&mut self, d: Decision, outcome: Outcome) {
        self.decision(Ok(d));
        let prev = self.head.clone();
        self.change(Action::Close).unwrap();
        let entries = self.l.history(self.head.work()).unwrap();
        let n = prev.sequence() as usize + 1;
        assert_eq!(entries.len(), n + 4);
        assert!(matches!(entries[n].event(),Event::StepClosed{step,..} if step=="draft"));
        assert!(matches!(entries[n+1].event(),Event::StepClosed{step,..} if step=="verify"));
        assert_eq!(entries[n + 2].event(), &Event::PlanClosed(outcome));
        for i in n..n + 3 {
            assert_eq!(
                View::replay(entries[i].receipt(), &entries[..=i])
                    .unwrap()
                    .lifecycle()
                    .phase,
                Phase::Closing
            );
        }
        assert_eq!(self.view().lifecycle().phase, Phase::Terminal(outcome));
    }
}
use loushang::harnesswork::lifecycle::*;
fn command(op: &str, action: Action) -> Command {
    Command {
        operation: op.into(),
        actor: "owner".into(),
        action,
    }
}
impl Supervisor for Archive {
    fn certify(&self, head: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if let Some(x) = self.forged.borrow().as_ref() {
            return Ok(x.clone());
        }
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            id: "proof".into(),
            decision: self.decision.borrow().unwrap_or(Ok(Decision::Ready))?,
        })
    }
}
#[test]
fn activation_is_early_optional_bound_and_only_for_two_distinct_roles() {
    let mut f = Fixture::new();
    f.link("draft");
    assert_eq!(f.change(Action::Start), Err(Error::Phase));
    let a = trial(1, "author", None);
    let intent = f.attempt(a.clone()).unwrap();
    f.head = intent.clone();
    assert_eq!(
        f.record(
            intent,
            a,
            Finding::Stopped {
                cancel: f.head.clone(),
                dispatched: false
            }
        ),
        Err(Error::Mismatch)
    );
    let mut f = Fixture::new();
    let mut a = spec("other");
    a.steps[1].role = a.steps[0].role.clone();
    f.head = f.l.accept(a).unwrap();
    assert_eq!(f.change(Action::Start), Err(Error::Phase));
    let mut f = Fixture::start();
    let other = Evidence::new(f.ev.reader().clone());
    assert_eq!(
        f.l.control(&f.head, command("pause", Action::Pause), &other),
        Err(Error::Foreign)
    );
    let first = f.l.find("admit-work").unwrap();
    assert_eq!(
        f.l.control(&first, command("c-0", Action::Pause), &f.ev),
        Err(Error::Conflict)
    );
    assert_eq!(
        f.l.control(&first, command("x", Action::Pause), &f.ev),
        Err(Error::Stale)
    );
}
#[test]
fn pause_blocks_both_gates_and_requires_new_clearance() {
    let mut f = Fixture::start();
    let a = trial(1, "author", None);
    f.change(Action::Pause).unwrap();
    assert_eq!(f.attempt(a.clone()), Err(Error::Phase));
    f.decision(Err(Issue::Denied));
    assert_eq!(
        f.change(Action::Resume),
        Err(Error::Evidence(Issue::Denied))
    );
    f.decision(Ok(Decision::Ready));
    f.change(Action::Resume).unwrap();
    f.head = f.attempt(a.clone()).unwrap();
    let intent = f.head.clone();
    f.change(Action::Pause).unwrap();
    assert_eq!(
        f.change(Action::Dispatch(intent.clone())),
        Err(Error::Phase)
    );
    assert_eq!(
        f.record(intent.clone(), a.clone(), produced("v1")),
        Err(Error::Phase)
    );
    f.change(Action::Resume).unwrap();
    assert_eq!(f.inspect(), Ok(Progress::Pending(intent.clone())));
    f.change(Action::Dispatch(intent.clone())).unwrap();
    assert_eq!(
        f.change(Action::Dispatch(intent.clone())),
        Err(Error::Phase)
    );
    f.change(Action::Pause).unwrap();
    f.record(intent, a, produced("v1")).unwrap();
    assert_eq!(f.view().lifecycle().phase, Phase::Paused);
    assert!(f.view().lifecycle().dispatched.is_none());
    assert_eq!(f.change(Action::Close), Err(Error::Phase));
    f.ev.reader().now.replace(Some(artifact("v2")));
    assert_eq!(f.change(Action::Resume), Err(Error::Outdated));
}
fn pending_review() -> (Fixture, Receipt, Attempt, Receipt) {
    let mut f = Fixture::start();
    let make = f.settle(trial(1, "writer", None), produced("v1"));
    assert_eq!(f.change(Action::Close), Err(Error::Phase));
    let review = trial(2, "checker", Some(&make));
    f.head = f.attempt(review.clone()).unwrap();
    let intent = f.head.clone();
    (f, make, review, intent)
}

#[test]
fn dispatch_rejects_changed_version() {
    let (mut f, _, _, intent) = pending_review();
    f.ev.reader().now.replace(Some(artifact("v2")));
    assert_eq!(
        f.change(Action::Dispatch(intent.clone())),
        Err(Error::Outdated)
    );
}

#[test]
fn close_rejects_changed_version_even_after_rollback() {
    let (mut f, _, review, intent) = pending_review();
    f.change(Action::Dispatch(intent.clone())).unwrap();
    f.record(intent, review, checked("v1", Verdict::Passed))
        .unwrap();
    f.decision(Ok(Decision::Settled));
    // 回滚到原内容也必须是新代次。
    for version in ["v2", "rollback-v3"] {
        f.ev.reader().now.replace(Some(artifact(version)));
        assert_eq!(f.change(Action::Close), Err(Error::Outdated));
    }
}

#[test]
fn terminal_is_last_and_requires_current_evidence() {
    let (mut f, make, review, intent) = pending_review();
    f.change(Action::Dispatch(intent.clone())).unwrap();
    let (r, p) = f.proof(intent, review, checked("v1", Verdict::Passed));
    let prior = f.head.clone();
    f.ev.reader().proofs.borrow_mut().push(p);
    f.head = f.report(&r).unwrap();
    let check = f.head.clone();
    f.ev.reader().issue.replace(Some(Issue::Missing));
    assert_eq!(
        f.change(Action::Close),
        Err(Error::Evidence(Issue::Missing))
    );
    f.ev.reader().issue.replace(None);
    assert_eq!(f.change(Action::Close), Err(Error::Mismatch));
    f.close(Decision::Settled, Outcome::Completed);
    let entries = f.l.history(f.head.work()).unwrap();
    let j = entries.len() - 4;
    assert!(matches!(entries[j].event(),Event::StepClosed{report:Some(r),..} if *r==make));
    assert!(matches!(entries[j+1].event(),Event::StepClosed{report:Some(r),..} if *r==check));
    let Event::Linked(link) = entries[j - 2].event() else {
        panic!()
    };
    let mut l = link.clone();
    l.source.position += 1;
    l.operation = "late".into();
    assert_eq!(f.l.link(&f.head, l), Err(Error::Phase));
    assert_eq!(f.attempt(trial(3, "new", None)), Err(Error::Phase));
    let mut late = r.clone();
    late.operation = "again".into();
    assert_eq!(f.report(&late), Err(Error::Phase));
    assert_eq!(f.change(Action::Close), Err(Error::Phase));
    assert_eq!(f.change(Action::Cancel), Err(Error::Phase));
    f.decision(Err(Issue::Denied));
    assert_eq!(f.l.report(&prior, r, &f.ev), Ok(check.clone()));
    let op = format!("c-{}", check.sequence());
    assert_eq!(
        f.l.control(&check, command(&op, Action::Close), &f.ev),
        Ok(Change::Recovered(f.head.clone()))
    );
    assert_eq!(f.l.history(f.head.work()).unwrap().len(), j + 4);
}
#[test]
fn cancelling_keeps_unknown_pending_until_join_and_verified_stop() {
    for dispatched in [false, true] {
        let mut f = Fixture::start();
        let a = trial(1, "writer", None);
        f.head = f.attempt(a.clone()).unwrap();
        let intent = f.head.clone();
        if dispatched {
            f.change(Action::Dispatch(intent.clone())).unwrap();
        }
        f.change(Action::Pause).unwrap();
        let cancel = f.change(Action::Cancel).unwrap();
        assert_eq!(
            f.change(Action::Dispatch(intent.clone())),
            Err(Error::Phase)
        );
        assert_eq!(f.change(Action::Resume), Err(Error::Phase));
        assert_eq!(f.change(Action::Cancel), Err(Error::Phase));
        assert_eq!(f.change(Action::Close), Err(Error::Phase));
        assert_eq!(
            f.record(
                intent.clone(),
                a.clone(),
                Finding::Stopped {
                    cancel: intent.clone(),
                    dispatched
                }
            ),
            Err(Error::Mismatch)
        );
        assert_eq!(
            f.record(
                intent.clone(),
                a.clone(),
                Finding::Stopped {
                    cancel: cancel.clone(),
                    dispatched: !dispatched
                }
            ),
            Err(Error::Mismatch)
        );
        f.record(
            intent,
            a,
            Finding::Stopped {
                cancel: cancel.clone(),
                dispatched,
            },
        )
        .unwrap();
        for issue in [
            Issue::Unsupported,
            Issue::TimedOut,
            Issue::Unconfirmed,
            Issue::Busy,
        ] {
            f.decision(Err(issue));
            assert_eq!(f.change(Action::Close), Err(Error::Evidence(issue)));
            assert_eq!(
                f.view().lifecycle().phase,
                Phase::Cancelling(cancel.clone())
            );
        }
        f.close(Decision::CancelSettled, Outcome::Cancelled);
    }
}
#[test]
fn late_pass_cannot_override_cancellation_or_cleanup_failure() {
    for (d, outcome) in [
        (Decision::CancelSettled, Outcome::Cancelled),
        (Decision::CancelFailed, Outcome::Failed),
    ] {
        let mut f = Fixture::start();
        let make = f.settle(trial(1, "writer", None), produced("v1"));
        let a = trial(2, "checker", Some(&make));
        let intent = f.begin(&a);
        f.change(Action::Cancel).unwrap();
        f.record(intent, a, checked("v1", Verdict::Passed)).unwrap();
        f.ev.reader().now.replace(None);
        f.decision(Ok(Decision::Settled));
        assert_eq!(f.change(Action::Close), Err(Error::Mismatch));
        f.close(d, outcome);
    }
}
#[test]
fn step_references_follow_latest_production_and_failed_work_is_explicit() {
    let mut f = Fixture::start();
    let make = f.settle(trial(1, "writer", None), produced("v1"));
    f.settle(
        trial(2, "checker", Some(&make)),
        checked("v1", Verdict::Rejected),
    );
    f.settle(
        trial(3, "writer", None),
        Finding::Failed(Failure::Execution),
    );
    f.close(Decision::Settled, Outcome::Failed);
    let entries = f.l.history(f.head.work()).unwrap();
    assert!(matches!(
        entries[entries.len() - 3].event(),
        Event::StepClosed { report: None, .. }
    ));
}
#[test]
fn reject_wrong_certificate_before_writing() {
    let mut f = Fixture::new();
    let valid = Certificate {
        head: f.head.clone(),
        command: command("c-0", Action::Start),
        id: "id".into(),
        decision: Decision::Ready,
    };
    for forged in [
        Certificate {
            head: Fixture::new().head,
            ..valid.clone()
        },
        Certificate {
            command: command("other", Action::Start),
            ..valid.clone()
        },
        Certificate {
            id: "".into(),
            ..valid.clone()
        },
        Certificate {
            decision: Decision::Settled,
            ..valid
        },
    ] {
        f.ev.reader().forged.replace(Some(forged));
        assert_eq!(f.change(Action::Start), Err(Error::Mismatch));
    }
}
#[test]
fn pause_quota_reserves_cancellation_and_closure() {
    let mut f = Fixture::start();
    for _ in 0..64 {
        f.change(Action::Pause).unwrap();
        f.change(Action::Resume).unwrap();
    }
    assert_eq!(f.change(Action::Pause), Err(Error::Capacity));
    f.change(Action::Cancel).unwrap();
    f.close(Decision::CancelSettled, Outcome::Cancelled);
}
#[test]
fn evidence_must_follow_its_control_boundary() {
    let mut f = Fixture::start();
    let a = trial(1, "writer", None);
    f.head = f.attempt(a.clone()).unwrap();
    let intent = f.head.clone();
    let (r, p) = f.proof(intent.clone(), a.clone(), produced("v1"));
    f.ev.reader().proofs.borrow_mut().push(p);
    f.change(Action::Dispatch(intent.clone())).unwrap();
    assert_eq!(f.report(&r), Err(Error::Mismatch));
    let (r, mut p) = f.proof(intent, a, produced("v1"));
    let cancel = f.change(Action::Cancel).unwrap();
    p.finding = Finding::Stopped {
        cancel,
        dispatched: true,
    };
    f.ev.reader().proofs.borrow_mut().push(p);
    assert_eq!(f.report(&r), Err(Error::Mismatch));
}
#[test]
fn same_cancel_racing_with_itself_only_one_first_delivery() {
    let mut f = Fixture::start();
    let intent = f.begin(&trial(1, "writer", None));
    let expected = f.head.clone();
    let owner = std::sync::Mutex::new((f.l, f.ev));
    let barrier = std::sync::Barrier::new(2);
    let cancel = || {
        barrier.wait();
        let mut owner = owner.lock().unwrap();
        let (l, ev) = &mut *owner;
        l.control(&expected, command("one", Action::Cancel), ev)
            .unwrap()
    };
    let (first, second) = std::thread::scope(|s| {
        let a = s.spawn(cancel);
        let b = s.spawn(cancel);
        (a.join().unwrap(), b.join().unwrap())
    });
    let request = match (first, second) {
        (Change::Applied(a), Change::Recovered(b)) | (Change::Recovered(b), Change::Applied(a)) => {
            assert_eq!(a, b);
            a
        }
        _ => panic!("expected one fresh request"),
    };
    let (mut ledger, ev) = owner.into_inner().unwrap();
    let entries = ledger.history(request.work()).unwrap();
    let view = View::replay(&request, entries).unwrap();
    assert_eq!(view.lifecycle().dispatched.as_ref(), Some(&intent));
    assert_eq!(view.lifecycle().phase, Phase::Cancelling(request.clone()));
    assert_eq!(
        ledger.control(&request, command("other", Action::Cancel), &ev),
        Err(Error::Phase)
    );
}
#[test]
fn rejected_review_can_close_failed_and_review_cannot_dispatch_for_other_work() {
    let mut f = Fixture::start();
    let make = f.settle(trial(1, "writer", None), produced("v1"));
    let review = trial(2, "checker", Some(&make));
    f.head = f.attempt(review.clone()).unwrap();
    let intent = f.head.clone();
    let other = f.l.accept(spec("second")).unwrap();
    assert_eq!(f.change(Action::Dispatch(other)), Err(Error::Phase));
    f.change(Action::Dispatch(intent.clone())).unwrap();
    f.record(intent, review, checked("v1", Verdict::Rejected))
        .unwrap();
    f.close(Decision::Settled, Outcome::Failed);
}

// 同一写者下并发控制必定串行。显式遍历同一前驱两种获胜顺序，
// 在宿主首次确认处启动一个真实任务，并检查取消信号及重取次数。
#[test]
fn competing_dispatch_and_cancel_drive_only_first_confirmations() {
    for dispatch_first in [false, true] {
        let mut f = Fixture::start();
        let a = trial(1, "writer", None);
        let intent = f.attempt(a.clone()).unwrap();
        let launch = command("dispatch", Action::Dispatch(intent.clone()));
        let cancel = command("cancel", Action::Cancel);
        let (first, second) = if dispatch_first {
            (launch, cancel.clone())
        } else {
            (cancel.clone(), launch)
        };
        let mut signal = None;
        let mut job = None;
        let mut signals = 0;
        let mut starts = 0;
        let mut drive = |c: &Command, change: Change| {
            if let Change::Applied(receipt) = change {
                match c.action {
                    Action::Dispatch(_) => {
                        starts += 1;
                        let (stop, wait) = std::sync::mpsc::channel();
                        let task = std::thread::spawn(move || wait.recv().unwrap());
                        job = Some(task);
                        signal = Some(stop);
                    }
                    Action::Cancel if job.is_some() => {
                        signals += 1;
                        signal.take().unwrap().send(receipt).unwrap();
                    }
                    Action::Cancel => {}
                    _ => panic!(),
                }
            }
        };
        let ack = f.l.control(&intent, first.clone(), &f.ev).unwrap();
        drive(&first, ack);
        let winner = f.l.find(&first.operation).unwrap();
        assert_eq!(
            f.l.control(&intent, second.clone(), &f.ev),
            Err(Error::Stale)
        );
        drive(&first, f.l.control(&intent, first.clone(), &f.ev).unwrap());
        if dispatch_first {
            drive(
                &cancel,
                f.l.control(&winner, cancel.clone(), &f.ev).unwrap(),
            );
            drive(
                &cancel,
                f.l.control(&winner, cancel.clone(), &f.ev).unwrap(),
            );
        } else {
            assert_eq!(f.l.control(&winner, second, &f.ev), Err(Error::Phase));
        }
        f.head = f.l.find("cancel").unwrap();
        assert_eq!(starts, usize::from(dispatch_first));
        assert_eq!(signals, starts);
        if let Some(task) = job {
            assert_eq!(task.join().unwrap(), f.head);
        }
        f.record(
            intent,
            a,
            Finding::Stopped {
                cancel: f.head.clone(),
                dispatched: dispatch_first,
            },
        )
        .unwrap();
        f.close(Decision::CancelSettled, Outcome::Cancelled);
    }
}
