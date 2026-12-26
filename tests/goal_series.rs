use loushang::harnesswork::{
    attempts::*,
    goal::{self, Change, Version, series::*},
    lifecycle::{self, Action as Control, Certificate, Command, Decision, Outcome, Supervisor},
    *,
};
use std::cell::{Cell, RefCell};
type G = goal::Error;

#[derive(Default)]
struct Store {
    interrupt: Cell<bool>,
    altered: RefCell<Option<Approval>>,
    denied: Cell<bool>,
    busy: Cell<bool>,
    missing: Cell<bool>,
    wrong: Cell<bool>,
    calls: Cell<usize>,
    reads: Cell<usize>,
    large: Cell<bool>,
    reports: RefCell<Vec<Proof>>,
    current: RefCell<Option<Artifact>>,
    closing: Cell<Option<Decision>>,
}
impl Policy for Store {
    fn confirm(&self, s: &Checkpoint, a: &Action) -> Result<Approval, Issue> {
        self.calls.set(self.calls.get() + 1);
        if let Some(changed) = self.altered.borrow().as_ref() {
            return Ok(changed.clone());
        }
        if self.denied.get() {
            return Err(Issue::Denied);
        }
        Ok(Approval {
            id: "proof".into(),
            basis: s.snapshot.version.clone(),
            action: a.clone(),
            previous: s.previous.as_ref().map(|p| p.terminal.clone()),
            feedback: if self.wrong.get() {
                None
            } else {
                s.previous.as_ref().and_then(|p| p.feedback.clone())
            },
        })
    }
}
impl Reader for Store {
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        self.current.borrow().clone().ok_or(Issue::Missing)
    }
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        self.reads.set(self.reads.get() + 1);
        if self.missing.get() {
            return Err(Issue::Missing);
        }
        // 此夹具的来源位置严格递增，位置命中后还须全字段相同。
        let reports = self.reports.borrow();
        let i = reports
            .binary_search_by_key(&s.position, |p| p.source.position)
            .map_err(|_| Issue::Missing)?;
        reports
            .get(i)
            .filter(|p| p.source == *s)
            .cloned()
            .ok_or(Issue::Missing)
    }
}
impl Supervisor for Store {
    fn certify(&self, head: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        if c.action == Control::Start && self.interrupt.get() {
            panic!("simulated callback interruption");
        }
        if self.busy.get() {
            return Err(Issue::Busy);
        }
        Ok(Certificate {
            head: head.clone(),
            command: c.clone(),
            id: "verified".into(),
            decision: if c.action == Control::Close {
                self.closing.get().ok_or(Issue::Unconfirmed)?
            } else {
                Decision::Ready
            },
        })
    }
}
fn request(id: &str) -> goal::Request {
    goal::Request {
        text: "check inventory".into(),
        requirements: vec![goal::Requirement {
            id: id.into(),
            text: "stock".into(),
            acceptance: "nonnegative".into(),
        }],
    }
}
fn scope() -> Scope {
    Scope {
        product: "stock".into(),
        workspace: "shop".into(),
    }
}
fn origin() -> Origin {
    Origin {
        store: "proof".into(),
        session: "one".into(),
        branch: "main".into(),
    }
}
fn cmd(n: &str, c: Control) -> Command {
    Command {
        operation: n.into(),
        action: c,
        actor: "lead".into(),
    }
}
struct Rig {
    g: Series,
    l: Ledger,
    e: Evidence<Store>,
}
impl Rig {
    fn new(limit: usize) -> Self {
        let l = Ledger::new(scope()).unwrap();
        let e = Evidence::new(Store::default());
        let g = Series::new("count", request("one"), limit, &l, &e).unwrap();
        Self { g, l, e }
    }
    fn v(&self) -> Version {
        self.g.current().snapshot.version.clone()
    }
    fn send(&mut self, action: Action) -> Result<Version, G> {
        let v = self.v();
        let key = format!("g-{}", v.sequence());
        let before = self.g.history().len();
        let r = self.g.apply(&key, &v, action.clone(), &mut self.l, &self.e);
        if r.is_ok() {
            let calls = self.e.reader().calls.get();
            assert_eq!(self.g.apply(&key, &v, action, &mut self.l, &self.e), r);
            assert_eq!(self.e.reader().calls.get(), calls);
            assert_eq!(self.g.history().len(), before + 1);
        } else {
            assert!(self.g.find(&key).is_none());
            assert_eq!(self.g.history().len(), before);
        }
        r
    }
    fn route(&self, context: &str) -> goal::Route {
        let mut route = goal::Route {
            basis: self.v(),
            method: "audit".into(),
            method_revision: 1,
            source: "policy".into(),
            context: context.into(),
            limit: 1,
            tasks: ["count", "review"]
                .map(|t| goal::Task {
                    step: Step {
                        id: t.into(),
                        role: t.into(),
                    },
                    action: "inspect".into(),
                    evidence: "record".into(),
                })
                .to_vec(),
            origins: vec![origin()],
        };
        if self.e.reader().large.get() {
            for t in &mut route.tasks {
                t.action = "a".repeat(2048);
                t.evidence = "b".repeat(2048);
            }
            for n in 1..128 {
                route.origins.push(Origin {
                    session: format!("other-{n}"),
                    ..origin()
                });
            }
        }
        route
    }
    fn prepare(&self, ctx: &str) -> Action {
        Action::Edit(Change::Prepare {
            route: self.route(ctx),
            reason: "audit".into(),
        })
    }
    fn ready(&mut self, n: usize) -> Action {
        let ctx = format!("ctx-{n}");
        let current = self.route(&ctx);
        self.send(self.prepare(&ctx)).unwrap();
        self.send(Action::Edit(Change::Confirm {
            current: current.clone(),
            reviewer: "manager".into(),
        }))
        .unwrap();
        Action::Assign {
            input: Box::new(goal::Assignment {
                current,
                work: WorkId {
                    scope: scope(),
                    id: format!("work-{n}"),
                },
                operation: format!("assign-{n}"),
                batch: format!("b-{n}"),
                binding: format!("spec-{n}"),
            }),
            start: cmd(&format!("open-{n}"), Control::Start),
        }
    }
    fn begin(&mut self, n: usize) -> Receipt {
        let a = self.ready(n);
        self.send(a).unwrap();
        self.g
            .current()
            .pending
            .as_ref()
            .unwrap()
            .started
            .clone()
            .unwrap()
    }
    fn control(&mut self, head: &Receipt, action: Control) -> Receipt {
        let c = cmd(&format!("w-{}-{}", head.work().id, head.sequence()), action);
        let lifecycle::Change::Applied(r) = self.l.control(head, c, &self.e).unwrap() else {
            panic!()
        };
        r
    }
    fn link(&mut self, head: &Receipt, step: &str) -> Receipt {
        let pos = head.sequence() + 1 + self.g.current().used as u64 * 20_000;
        let source = Source {
            work: head.work().clone(),
            origin: origin(),
            position: pos,
            version: format!("version-{pos}"),
        };
        self.l
            .link(
                head,
                Link {
                    operation: format!("note-{pos}"),
                    step: step.into(),
                    source,
                },
            )
            .unwrap()
    }
    fn report(&mut self, head: &Receipt, subject: Option<Receipt>, finding: Finding) -> Receipt {
        let step = if subject.is_some() { "review" } else { "count" };
        let key = format!("{}-{}", head.work().id, head.sequence());
        let a = Attempt {
            operation: format!("attempt-{key}"),
            step: step.into(),
            actor: step.into(),
            effect: format!("effect-{key}"),
            subject,
        };
        let intent = self.l.attempt(head, a.clone(), &self.e).unwrap();
        let dispatched = self.control(&intent, Control::Dispatch(intent.clone()));
        let linked = self.link(&dispatched, step);
        let Event::Linked(link) = self.l.history(head.work()).unwrap().last().unwrap().event()
        else {
            panic!()
        };
        if let Finding::Produced(x) = &finding {
            self.e.reader().current.replace(Some(x.clone()));
        }
        self.e.reader().reports.borrow_mut().push(Proof {
            source: link.source.clone(),
            actor: a.actor,
            effect: a.effect,
            subject: a.subject,
            attempt: intent.clone(),
            finding,
        });
        self.l
            .report(
                &linked,
                Report {
                    operation: format!("done-{key}"),
                    attempt: intent,
                    link: linked.clone(),
                },
                &self.e,
            )
            .unwrap()
    }
    fn close(&mut self, head: &Receipt, d: Decision) -> Receipt {
        self.e.reader().closing.set(Some(d));
        self.control(head, Control::Close)
    }
}
fn revise(item: &str) -> Action {
    Action::Edit(Change::Revise {
        request: request(item),
        reason: "new input".into(),
    })
}
#[test]
fn pause_invalidates_sampling_and_human_confirmation() {
    let mut r = Rig::new(2);
    let original = r.v();
    let late = r.prepare("old");
    r.send(Action::Pause).unwrap();
    assert_eq!(
        r.g.apply("late", &original, late, &mut r.l, &r.e),
        Err(G::Stale)
    );
    r.e.reader().denied.set(true);
    assert_eq!(
        r.send(Action::Resume),
        Err(G::Work(Error::Evidence(Issue::Denied)))
    );
    r.e.reader().denied.set(false);
    r.send(Action::Resume).unwrap();
    let old = r.ready(1);
    r.send(Action::Pause).unwrap();
    assert!(r.g.current().snapshot.reviewer.is_none());
    assert_eq!(r.send(old.clone()), Err(G::Phase));
    r.send(Action::Resume).unwrap();
    assert_eq!(r.send(old), Err(G::Phase));
    assert!(r.l.find("assign-1").is_none());
}
#[test]
fn activation_failure_quarantines_until_explicit_retry_under_original_owner() {
    let mut r = Rig::new(2);
    let a = r.ready(1);
    let v = r.v();
    r.e.reader().busy.set(true);
    let confirmed = r.send(a.clone()).unwrap();
    let p = r.g.current().pending.clone().unwrap();
    assert_eq!(p.issue, Some(Error::Evidence(Issue::Busy)));
    assert_eq!(p.started, None);
    assert_eq!(r.l.history(p.admission.work()).unwrap().len(), 1);
    assert_eq!(r.send(r.prepare("next")), Err(G::Phase));
    assert_eq!(
        r.send(Action::Activate(cmd("open-1", Control::Start))),
        Err(G::Work(Error::Evidence(Issue::Busy)))
    );
    r.e.reader().busy.set(false);
    assert_eq!(
        r.g.apply("g-2", &v, a.clone(), &mut r.l, &r.e),
        Ok(confirmed.clone())
    );
    assert_eq!(
        r.g.apply("g-2", &v, Action::Pause, &mut r.l, &r.e),
        Err(G::Conflict)
    );
    assert!(r.l.find("open-1").is_none());
    let mut other = Ledger::new(scope()).unwrap();
    assert_eq!(r.g.apply("g-2", &v, a, &mut other, &r.e), Err(G::Foreign));
    assert_eq!(
        r.g.apply(
            "wait",
            &confirmed,
            Action::Pause,
            &mut r.l,
            &Evidence::new(Store::default())
        ),
        Err(G::Foreign)
    );
    r.send(Action::Activate(cmd("open-1", Control::Start)))
        .unwrap();
    assert_eq!(
        r.g.current().pending.as_ref().unwrap().started,
        r.l.find("open-1")
    );
    assert_eq!(r.g.current().used, 1);
}
#[test]
fn old_success_carries_original_revision_and_does_not_cover_new_requirements() {
    let mut r = Rig::new(2);
    let h = r.begin(1);
    let a = Artifact {
        id: "table".into(),
        version: "v1".into(),
    };
    let made = r.report(&h, None, Finding::Produced(a.clone()));
    r.send(Action::Pause).unwrap();
    r.send(revise("two")).unwrap();
    assert_eq!(r.send(Action::Resume), Err(G::Phase));
    let check = r.report(
        &made,
        Some(made.clone()),
        Finding::Checked {
            artifact: a,
            verdict: Verdict::Passed,
        },
    );
    assert_eq!(r.send(Action::Record(check.clone())), Err(G::Phase));
    let terminal = r.close(&check, Decision::Settled);
    assert_eq!(r.send(Action::Record(check)), Err(G::Stale));
    r.send(Action::Record(terminal)).unwrap();
    let now = r.g.current();
    let p = now.previous.as_ref().unwrap();
    assert!(now.paused);
    assert_eq!(p.revision, 1);
    assert_eq!(now.snapshot.revision, 2);
    assert_eq!(p.outcome, Outcome::Completed);
    assert!(now.snapshot.candidate.is_none());
    assert_eq!(r.send(revise("one")), Err(G::Invalid));
    r.send(Action::Resume).unwrap();
    r.begin(2);
    assert_eq!(r.g.current().used, 2);
}
#[test]
fn missing_proof_and_unrelated_feedback_block_new_work() {
    let mut r = Rig::new(2);
    let h = r.begin(1);
    let report = r.report(&h, None, Finding::Failed(Failure::Execution));
    let end = r.close(&report, Decision::Settled);
    r.e.reader().missing.set(true);
    assert_eq!(
        r.send(Action::Record(end.clone())),
        Err(G::Work(Error::Evidence(Issue::Missing)))
    );
    assert!(r.g.current().pending.is_some());
    r.e.reader().missing.set(false);
    r.send(Action::Record(end)).unwrap();
    assert_eq!(
        r.g.current().previous.as_ref().unwrap().feedback.as_ref(),
        Some(&report)
    );
    assert_eq!(r.send(r.prepare("ctx-1")), Err(G::Changed));
    r.e.reader().wrong.set(true);
    assert_eq!(r.send(r.prepare("ctx-2")), Err(G::Changed));
    r.e.reader().wrong.set(false);
    let advance = r.ready(2);
    r.e.reader().missing.set(true);
    assert_eq!(
        r.send(advance.clone()),
        Err(G::Work(Error::Evidence(Issue::Missing)))
    );
    assert!(r.l.find("assign-2").is_none());
    r.e.reader().missing.set(false);
    r.send(advance).unwrap();
    assert_eq!(
        r.g.current().approval.as_ref().unwrap().feedback.as_ref(),
        Some(&report)
    );
}
#[test]
fn rejected_review_then_changed_artifact_cannot_close_normally() {
    let mut r = Rig::new(2);
    let h = r.begin(1);
    let a = Artifact {
        id: "table".into(),
        version: "v1".into(),
    };
    let made = r.report(&h, None, Finding::Produced(a.clone()));
    let review = r.report(
        &made,
        Some(made.clone()),
        Finding::Checked {
            artifact: a,
            verdict: Verdict::Rejected,
        },
    );
    r.e.reader().current.replace(Some(Artifact {
        id: "table".into(),
        version: "v2".into(),
    }));
    r.e.reader().closing.set(Some(Decision::Settled));
    assert_eq!(
        r.l.control(&review, cmd("late", Control::Close), &r.e),
        Err(Error::Outdated)
    );
    assert_eq!(r.send(r.prepare("next")), Err(G::Phase));
    let cancel = r.control(&review, Control::Cancel);
    assert_eq!(r.send(Action::Record(cancel.clone())), Err(G::Phase));
    let end = r.close(&cancel, Decision::CancelFailed);
    r.send(Action::Record(end)).unwrap();
    assert_eq!(r.g.current().previous.as_ref().unwrap().feedback, None);
}
#[test]
fn full_work_still_has_room_for_cancellation_and_goal_record() {
    let mut r = Rig::new(1);
    let mut h = r.begin(1);
    for _ in 0..128 {
        h = r.report(&h, None, Finding::Failed(Failure::Input));
    }
    for _ in 128..16384 {
        h = r.link(&h, "count");
    }
    for _ in 0..64 {
        h = r.control(&h, Control::Pause);
        h = r.control(&h, Control::Resume);
    }
    let cancel = r.control(&h, Control::Cancel);
    let end = r.close(&cancel, Decision::CancelSettled);
    assert_eq!(r.l.history(end.work()).unwrap().len(), 16903);
    r.send(Action::Record(end)).unwrap();
    assert!(r.g.current().pending.is_none());
    assert_eq!(r.send(Action::Resume), Err(G::Budget));
}
#[test]
fn last_admission_reserves_quarantine_and_record_slots() {
    let mut r = Rig::new(2);
    for n in 0..123 {
        r.send(revise(&format!("req-{n}"))).unwrap();
    }
    let a = r.ready(1);
    r.e.reader().busy.set(true);
    r.send(a).unwrap();
    assert_eq!(r.send(Action::Pause), Err(G::Capacity));
    r.e.reader().busy.set(false);
    r.send(Action::Activate(cmd("open-1", Control::Start)))
        .unwrap();
    let h = r.l.find("open-1").unwrap();
    let c = r.control(&h, Control::Cancel);
    let end = r.close(&c, Decision::CancelSettled);
    r.send(Action::Record(end)).unwrap();
    assert_eq!(r.v().sequence(), 128);
    assert_eq!(r.send(r.prepare("extra")), Err(G::Capacity));
}

#[test]
fn explicit_refusal_consumes_one_slot_and_a_new_confirmation_is_required() {
    let mut r = Rig::new(2);
    r.l.accept(Admission {
        operation: "other".into(),
        work: WorkId {
            scope: scope(),
            id: "work-1".into(),
        },
        target: "unrelated".into(),
        revision: 1,
        batch: "b".into(),
        method: "one".into(),
        method_revision: 1,
        binding: "other".into(),
        steps: vec![Step {
            id: "alone".into(),
            role: "one".into(),
        }],
        origins: vec![origin()],
    })
    .unwrap();
    let a = r.ready(1);
    r.send(a.clone()).unwrap();
    assert_eq!(
        r.g.current().snapshot.outcome,
        Some(goal::Disposition::Refused(Error::Conflict))
    );
    assert!(r.g.current().pending.is_none());
    assert_eq!(r.g.current().used, 1);
    assert_eq!(r.send(a), Err(G::Phase));
    assert!(r.l.find("open-1").is_none());
    r.begin(2);
    assert_eq!(r.g.current().used, 2);
}

#[test]
fn wrong_work_ignored_and_cancelled_batch_must_be_recorded_before_replanning() {
    let mut r = Rig::new(2);
    let mut other = Rig::new(1);
    let h = r.begin(1);
    let cancel = r.control(&h, Control::Cancel);
    let end = r.close(&cancel, Decision::CancelSettled);
    let h2 = other.begin(1);
    let c2 = other.control(&h2, Control::Cancel);
    let forged = other.close(&c2, Decision::CancelSettled);
    assert_eq!(forged.work(), end.work());
    assert_eq!(forged.sequence(), end.sequence());
    let before = r.g.history().to_vec();
    let log = r.l.history(end.work()).unwrap().to_vec();
    assert_eq!(r.send(Action::Record(forged)), Err(G::Foreign));
    assert_eq!(r.send(Action::Record(cancel)), Err(G::Stale));
    assert_eq!(r.g.history(), before);
    assert_eq!(r.l.history(end.work()).unwrap(), log);
    assert_eq!(r.send(r.prepare("ctx-2")), Err(G::Phase));
    let before = r.v();
    let result = r.send(Action::Record(end.clone())).unwrap();
    let next = r.begin(2);
    assert_eq!(
        r.g.apply("g-3", &before, Action::Record(end.clone()), &mut r.l, &r.e),
        Ok(result)
    );
    assert_eq!(r.send(Action::Record(end)), Err(G::Foreign));
    assert_eq!(
        r.g.current().pending.as_ref().unwrap().started.as_ref(),
        Some(&next)
    );
}

#[test]
fn revise_before_admission_rejects_late_route_and_invalid_start_does_not_admit() {
    let mut r = Rig::new(2);
    let route = r.prepare("old-context");
    r.send(revise("two")).unwrap();
    assert_eq!(r.send(route), Err(G::Stale));
    let mut advance = r.ready(1);
    let Action::Assign { input, start } = &mut advance else {
        panic!()
    };
    start.operation = input.operation.clone();
    assert_eq!(r.send(advance), Err(G::Conflict));
    assert!(r.l.find("assign-1").is_none());
    assert_eq!(r.g.current().used, 0);
}

#[test]
fn activation_unwind_keeps_original_admission_and_quota_when_reused() {
    let mut r = Rig::new(2);
    let a = r.ready(1);
    let original = r.v();
    r.e.reader().interrupt.set(true);
    let interrupted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.send(a.clone())));
    assert!(interrupted.is_err());
    let assigned = r.v();
    assert_eq!(assigned.sequence(), original.sequence() + 1);
    let recorded = r.g.find("g-2").unwrap();
    let pending = recorded.pending.clone().unwrap();
    assert_eq!(pending.started, None);
    assert_eq!(pending.issue, None);
    assert_eq!(pending.assigned, assigned);
    assert_eq!(r.l.find("assign-1"), Some(pending.admission.clone()));
    assert_eq!(r.l.history(pending.admission.work()).unwrap().len(), 1);
    assert_eq!(recorded.used, 1);
    assert_eq!(
        r.g.apply("new-pause", &original, Action::Pause, &mut r.l, &r.e),
        Err(G::Stale)
    );
    // 仍在触发 panic 的状态，精确重取不执行任何回调。
    assert_eq!(
        r.g.apply("g-2", &original, a.clone(), &mut r.l, &r.e),
        Ok(assigned.clone())
    );
    assert_eq!(
        r.g.apply(
            "g-2",
            &original,
            a.clone(),
            &mut Ledger::new(scope()).unwrap(),
            &r.e
        ),
        Err(G::Foreign)
    );
    r.send(Action::Pause).unwrap();
    r.send(revise("two")).unwrap();
    assert_eq!(r.send(Action::Resume), Err(G::Phase));
    assert_eq!(r.send(r.prepare("ctx-2")), Err(G::Phase));
    assert_eq!(r.send(a), Err(G::Phase));
    assert_eq!(r.g.current().pending.as_ref(), Some(&pending));
    let retry = Action::Activate(cmd("reactivate", Control::Start));
    let snapshot = r.g.current().clone();
    let interrupted =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.send(retry.clone())));
    assert!(interrupted.is_err());
    assert_eq!(r.g.current(), &snapshot);
    assert_eq!(
        r.g.apply(
            "wake",
            &r.v(),
            retry.clone(),
            &mut r.l,
            &Evidence::new(Store::default())
        ),
        Err(G::Foreign)
    );
    r.e.reader().interrupt.set(false);
    r.send(retry).unwrap();
    let started = r.l.find("reactivate").unwrap();
    assert_eq!(started.work(), pending.admission.work());
    assert!(r.l.find("open-1").is_none());
    let cancel = r.control(&started, Control::Cancel);
    let end = r.close(&cancel, Decision::CancelSettled);
    r.send(Action::Record(end)).unwrap();
    assert_eq!(r.g.current().previous.as_ref().unwrap().assigned, assigned);
    assert_eq!(r.g.current().previous.as_ref().unwrap().revision, 1);
    assert_eq!(r.g.current().snapshot.revision, 2);
    assert_eq!(r.g.current().used, 1);
    r.send(Action::Resume).unwrap();
    r.begin(2);
    assert_eq!(r.g.current().used, 2);
    for (i, s) in r.g.history().iter().enumerate() {
        assert_eq!(s.snapshot.version.sequence(), i as u64);
    }
}

#[test]
fn quarantine_detects_external_writer_instead_of_guessing_ready() {
    let mut r = Rig::new(2);
    r.e.reader().busy.set(true);
    let a = r.ready(1);
    r.send(a).unwrap();
    let admission = r.g.current().pending.as_ref().unwrap().admission.clone();
    // 故意破坏宿主隔离，模拟另一写者擅自登记来源。
    r.link(&admission, "count");
    r.e.reader().busy.set(false);
    assert_eq!(
        r.send(Action::Activate(cmd("retry", Control::Start))),
        Err(G::Unverified)
    );
    assert!(r.l.find("retry").is_none());
    assert_eq!(r.send(r.prepare("ctx-2")), Err(G::Phase));
}

#[test]
fn third_batch_rechecks_first_batch_at_each_gate() {
    let mut r = Rig::new(3);
    for i in [1, 2] {
        let head = r.begin(i);
        let report = r.report(&head, None, Finding::Failed(Failure::Input));
        let end = r.close(&report, Decision::Settled);
        r.send(Action::Record(end)).unwrap();
    }
    r.send(Action::Pause).unwrap();
    let corrupt = |r: &Rig| {
        let mut proofs = r.e.reader().reports.borrow_mut();
        assert_eq!(proofs.len(), 2);
        proofs[0].finding = Finding::Failed(Failure::Execution);
    };
    let restore = |r: &Rig| {
        r.e.reader().reports.borrow_mut()[0].finding = Finding::Failed(Failure::Input);
    };
    corrupt(&r);
    assert_eq!(r.send(Action::Resume), Err(G::Work(Error::Mismatch)));
    restore(&r);
    r.send(Action::Resume).unwrap();
    corrupt(&r);
    assert_eq!(r.send(r.prepare("ctx-3")), Err(G::Work(Error::Mismatch)));
    restore(&r);
    let advance = r.ready(3);
    corrupt(&r);
    assert_eq!(r.send(advance.clone()), Err(G::Work(Error::Mismatch)));
    assert!(r.l.find("assign-3").is_none());
    assert_eq!(r.g.current().used, 2);
    restore(&r);
    r.send(advance).unwrap();
    assert_eq!(r.g.current().used, 3);
}

#[test]
fn reject_approval_with_wrong_basis_predecessor_or_action() {
    let mut r = Rig::new(2);
    let h = r.begin(1);
    let report = r.report(&h, None, Finding::Failed(Failure::Input));
    let end = r.close(&report, Decision::Settled);
    r.send(Action::Record(end)).unwrap();
    let next = r.prepare("ctx-2");
    let valid = r.e.reader().confirm(r.g.current(), &next).unwrap();
    for invalid in [
        Approval {
            basis: r.g.history()[0].snapshot.version.clone(),
            ..valid.clone()
        },
        Approval {
            previous: Some(report),
            ..valid.clone()
        },
        Approval {
            action: Action::Pause,
            ..valid.clone()
        },
    ] {
        r.e.reader().altered.replace(Some(invalid));
        assert_eq!(r.send(next.clone()), Err(G::Changed));
    }
    r.e.reader().altered.replace(None);
    r.send(next).unwrap();
}
#[test]
fn oversized_arguments_never_reach_policy() {
    let mut r = Rig::new(1);
    let mut request = r.prepare("current");
    if let Action::Edit(Change::Prepare { route, .. }) = &mut request {
        route.tasks[0].evidence = "x".repeat(2049);
    }
    assert_eq!(r.send(request), Err(G::Invalid));
    assert_eq!(r.e.reader().calls.get(), 0);
    let mut next = r.ready(1);
    if let Action::Assign { input, .. } = &mut next {
        input.binding = "x".repeat(129);
    }
    let before = r.e.reader().calls.get();
    assert_eq!(r.send(next), Err(G::Invalid));
    assert_eq!(r.e.reader().calls.get(), before);
}
#[test]
fn command_capacity_can_fill_before_batch_cap() {
    let mut r = Rig::new(32);
    for i in 1..=31 {
        let h = r.begin(i);
        let cancel = r.control(&h, Control::Cancel);
        let end = r.close(&cancel, Decision::CancelSettled);
        r.send(Action::Record(end)).unwrap();
    }
    let a = r.ready(32);
    assert_eq!(r.v().sequence(), 126);
    assert_eq!(r.send(a), Err(G::Capacity));
    assert_eq!(r.g.current().used, 31);
    assert!(r.l.find("assign-32").is_none());
}

#[test]
fn missing_proof_then_revise_records_the_previous_terminal_once() {
    let mut r = Rig::new(2);
    let head = r.begin(1);
    let failure = r.report(&head, None, Finding::Failed(Failure::Execution));
    let end = r.close(&failure, Decision::Settled);
    let before = r.v();
    let older = Action::Record(end.clone());
    let size = r.l.history(end.work()).unwrap().len();
    r.e.reader().missing.set(true);
    assert_eq!(
        r.g.apply("record", &before, older.clone(), &mut r.l, &r.e),
        Err(G::Work(Error::Evidence(Issue::Missing)))
    );
    r.send(revise("two")).unwrap();
    assert!(r.g.find("record").is_none());
    assert!(r.g.current().pending.is_some());
    r.e.reader().missing.set(false);
    assert_eq!(
        r.g.apply("record", &before, older.clone(), &mut r.l, &r.e),
        Err(G::Stale)
    );
    r.send(older).unwrap();
    let now = r.g.current();
    assert_eq!(now.snapshot.revision, 2);
    let previous = now.previous.as_ref().unwrap();
    assert_eq!(previous.revision, 1);
    assert_eq!(previous.terminal, end);
    assert_eq!(previous.feedback, Some(failure));
    assert!(now.pending.is_none());
    assert_eq!(
        r.g.history()
            .iter()
            .filter(|c| matches!(c.action.as_deref(), Some(Action::Record(_))))
            .count(),
        1
    );
    assert_eq!(r.l.history(end.work()).unwrap().len(), size);
}

#[test]
fn final_reserved_record_survives_missing_evidence_with_both_logs_at_capacity() {
    let mut r = Rig::new(1);
    for i in 0..123 {
        r.send(revise(&format!("req-{i}"))).unwrap();
    }
    let a = r.ready(1);
    r.e.reader().busy.set(true);
    r.send(a).unwrap();
    r.e.reader().busy.set(false);
    r.send(Action::Activate(cmd("open-1", Control::Start)))
        .unwrap();
    let mut h = r.l.find("open-1").unwrap();
    for _ in 0..128 {
        h = r.report(&h, None, Finding::Failed(Failure::Execution));
    }
    for _ in 128..16384 {
        h = r.link(&h, "count");
    }
    for _ in 0..64 {
        h = r.control(&h, Control::Pause);
        h = r.control(&h, Control::Resume);
    }
    let cancel = r.control(&h, Control::Cancel);
    let end = r.close(&cancel, Decision::CancelSettled);
    assert_eq!(end.sequence(), 16902);
    assert_eq!(r.v().sequence(), 127);
    assert_eq!(r.g.current().used, r.g.current().limit);
    r.e.reader().missing.set(true);
    let record = Action::Record(end.clone());
    assert_eq!(
        r.send(record.clone()),
        Err(G::Work(Error::Evidence(Issue::Missing)))
    );
    assert_eq!(r.send(revise("late")), Err(G::Capacity));
    assert!(r.g.current().pending.is_some());
    r.e.reader().missing.set(false);
    r.send(record).unwrap();
    assert_eq!(r.v().sequence(), 128);
    assert!(r.g.current().pending.is_none());
    assert_eq!(r.l.history(end.work()).unwrap().len(), 16903);
}

#[test]
fn large_routes_recheck_all_reports_on_every_batch_without_rechecking_exact_retries() {
    let mut r = Rig::new(32);
    r.e.reader().large.set(true);
    let mut total = 0;
    for n in 1..=31 {
        let before = r.e.reader().reads.get();
        let mut head = r.begin(n);
        let reads = r.e.reader().reads.get() - before;
        assert_eq!(reads, 2 * (n - 1) * 128); // Prepare 和 Assign 各一次；Rig::send 还精确重取每条命令。
        total += reads;
        for _ in 0..128 {
            head = r.report(&head, None, Finding::Failed(Failure::Input));
        }
        let end = r.close(&head, Decision::Settled);
        r.send(Action::Record(end)).unwrap();
    }
    assert_eq!(total, 119040);
    assert_eq!(r.g.current().used, 31);
    assert_eq!(r.v().sequence(), 124);
}
