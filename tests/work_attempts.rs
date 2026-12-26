use loushang::harnesswork::{attempts::*, *};
use std::cell::RefCell;

#[derive(Default, Clone)]
struct Archive {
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
    fn open(&mut self, a: Attempt, finding: Finding) -> (Report, Proof) {
        self.head = self.attempt(a.clone()).unwrap();
        let attempt = self.head.clone();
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
    fn settle(&mut self, a: Attempt, finding: Finding) -> Receipt {
        let (r, p) = self.open(a, finding);
        if let Finding::Produced(x) = &p.finding {
            self.ev.reader().now.replace(Some(x.clone()));
        }
        self.ev.reader().proofs.borrow_mut().push(p);
        self.head = self.report(&r).unwrap();
        self.head.clone()
    }
}

#[test]
fn pending_cannot_turn_into_success_by_message_or_start_another_attempt() {
    let mut f = Fixture::new();
    assert_eq!(f.inspect(), Ok(Progress::Idle));
    let (r, _) = f.open(trial(1, "author", None), produced("v1"));
    let old = f.head.clone();
    assert_eq!(f.inspect(), Ok(Progress::Pending(r.attempt.clone())));
    for issue in [
        Issue::Missing,
        Issue::Denied,
        Issue::Busy,
        Issue::Corrupt,
        Issue::Unconfirmed,
    ] {
        f.ev.reader().issue.replace(Some(issue));
        assert_eq!(f.report(&r), Err(Error::Evidence(issue)));
        assert_eq!(f.l.find(&r.operation), None);
    }
    f.ev.reader().issue.replace(None);
    assert_eq!(f.report(&r), Err(Error::Evidence(Issue::Missing)));
    assert_eq!(f.attempt(trial(2, "author", None)), Err(Error::Phase));
    assert_eq!(
        f.l.history(old.work()).unwrap().last().unwrap().receipt(),
        &old
    );
}

#[test]
fn failed_attempt_and_rejected_check_are_distinct_and_history_survives() {
    let mut f = Fixture::new();
    let failure = Finding::Failed(Failure::Execution);
    let first = f.settle(trial(1, "alice", None), failure.clone());
    assert_eq!(
        f.inspect(),
        Ok(Progress::Observed(first.clone(), failure.clone()))
    );
    let patch = f.settle(trial(2, "bob", None), produced("v1"));
    for actor in ["alice", "bob"] {
        assert_eq!(
            f.attempt(trial(3, actor, Some(&patch))),
            Err(Error::Participant)
        );
    }
    let rejected = checked("v1", Verdict::Rejected);
    let report = f.settle(trial(3, "carol", Some(&patch)), rejected.clone());
    assert_eq!(
        f.inspect(),
        Ok(Progress::Observed(report.clone(), rejected))
    );
    assert_eq!(
        f.attempt(trial(4, "extra", Some(&patch))),
        Err(Error::Phase)
    );
    let revision = f.settle(trial(4, "bob", None), produced("v2"));
    assert_eq!(
        f.attempt(trial(5, "carol", Some(&patch))),
        Err(Error::Phase)
    );
    let verdict = checked("v2", Verdict::Passed);
    let end = f.settle(trial(5, "carol", Some(&revision)), verdict.clone());
    assert_eq!(
        f.inspect(),
        Ok(Progress::Observed(end.clone(), verdict.clone()))
    );
    assert_eq!(f.l.inspect(&report, &f.ev), Err(Error::Stale));
    let history = f.l.history(end.work()).unwrap().to_vec();
    drop(f);
    assert_eq!(
        View::replay(&end, &history).unwrap().progress(),
        &Progress::Observed(end.clone(), verdict)
    );
    assert_eq!(
        View::replay(&first, &history[..=first.sequence() as usize])
            .unwrap()
            .progress(),
        &Progress::Observed(first.clone(), failure)
    );
    assert!(matches!(
        View::replay(&end, &history[1..]),
        Err(Error::History)
    ));
    let Event::Reported(r, _) = history[report.sequence() as usize].event() else {
        panic!()
    };
    let Event::Linked(source) = history[r.link.sequence() as usize].event() else {
        panic!()
    };
    assert_eq!(source.source.origin.session, "checking");
    assert_eq!(source.source.version, "record-8");
}

#[test]
fn same_version_string_does_not_replace_explicit_subject_or_last_attempt() {
    let mut f = Fixture::new();
    let old = f.settle(trial(1, "user", None), produced("v1"));
    let latest = f.settle(trial(2, "user", None), produced("v1"));
    assert_eq!(f.attempt(trial(3, "tester", Some(&old))), Err(Error::Phase));
    f.settle(
        trial(3, "tester", Some(&latest)),
        Finding::Failed(Failure::Input),
    );
    f.settle(
        trial(4, "tester", Some(&latest)),
        checked("v1", Verdict::Passed),
    );
    let (r, p) = f.open(trial(5, "user", None), Finding::Failed(Failure::Execution));
    assert_eq!(f.inspect(), Ok(Progress::Pending(r.attempt.clone())));
    f.ev.reader().proofs.borrow_mut().push(p);
    f.head = f.report(&r).unwrap();
    assert_eq!(
        f.attempt(trial(6, "tester", Some(&latest))),
        Err(Error::Phase)
    );
}

#[test]
fn failed_rewrite_even_without_prior_verdict_invalidates_output() {
    let mut f = Fixture::new();
    let old = f.settle(trial(1, "user", None), produced("v1"));
    f.settle(trial(2, "user", None), Finding::Failed(Failure::Input));
    assert_eq!(f.attempt(trial(3, "tester", Some(&old))), Err(Error::Phase));
}

#[test]
fn exact_origin_attempt_subject_actor_effect_and_material_are_required() {
    let mut f = Fixture::new();
    let patch = f.settle(trial(1, "writer", None), produced("v1"));
    let (r, p) = f.open(
        trial(2, "checker", Some(&patch)),
        checked("v1", Verdict::Passed),
    );
    for index in 0..8 {
        let mut fake = p.clone();
        match index {
            0 => fake.source.version = "other".into(),
            1 => fake.source.work.id = "another".into(),
            2 => fake.attempt = patch.clone(),
            3 => fake.actor = "writer".into(),
            4 => fake.effect = "other".into(),
            5 => fake.subject = None,
            6 => fake.finding = checked("v2", Verdict::Passed),
            _ => fake.finding = produced("v1"),
        }
        f.ev.reader().proofs.borrow_mut().push(fake);
        assert_eq!(
            f.report(&r),
            Err(if index < 2 {
                Error::Evidence(Issue::Missing)
            } else {
                Error::Mismatch
            })
        );
        f.ev.reader().proofs.borrow_mut().pop();
        assert_eq!(f.l.find(&r.operation), None);
    }
    f.ev.reader().proofs.borrow_mut().push(p);
    f.head = f.report(&r).unwrap();
    assert!(matches!(
        f.inspect(),
        Ok(Progress::Observed(_, Finding::Checked { .. }))
    ));
}

#[test]
fn new_version_before_review_refuses_to_start_and_rollback_gets_new_generation() {
    let mut f = Fixture::new();
    let patch = f.settle(trial(1, "writer", None), produced("v1"));
    for generation in ["v2", "rollback-v3"] {
        f.ev.reader().now.replace(Some(artifact(generation)));
        assert_eq!(
            f.attempt(trial(2, "tester", Some(&patch))),
            Err(Error::Outdated)
        );
    }
}

#[test]
fn change_during_review_records_history_but_rejects_current_use() {
    let mut f = Fixture::new();
    let patch = f.settle(trial(1, "writer", None), produced("v1"));
    let (r, p) = f.open(
        trial(2, "tester", Some(&patch)),
        checked("v1", Verdict::Passed),
    );
    f.ev.reader().proofs.borrow_mut().push(p);
    f.ev.reader().now.replace(Some(artifact("v2")));
    f.head = f.report(&r).unwrap();
    assert_eq!(f.inspect(), Err(Error::Outdated));
    f.ev.reader().now.replace(None);
    assert_eq!(f.inspect(), Err(Error::Evidence(Issue::Missing)));
}

#[test]
fn lost_original_corrupt_source_or_new_version_cannot_confirm_an_old_success() {
    let mut f = Fixture::new();
    let patch = f.settle(trial(1, "writer", None), produced("v1"));
    f.settle(
        trial(2, "tester", Some(&patch)),
        checked("v1", Verdict::Passed),
    );
    let removed = f.ev.reader().proofs.borrow_mut().remove(0);
    assert_eq!(f.inspect(), Err(Error::Evidence(Issue::Missing)));
    f.ev.reader().proofs.borrow_mut().push(removed);
    f.ev.reader().proofs.borrow_mut()[0].finding = checked("v1", Verdict::Rejected);
    assert_eq!(f.inspect(), Err(Error::Mismatch));
    let other = Evidence::new(f.ev.reader().clone());
    assert_eq!(f.l.inspect(&f.head, &other), Err(Error::Foreign));
}

#[test]
fn same_source_number_on_another_ledger_and_earlier_or_unrelated_links_fail() {
    let mut f = Fixture::new();
    let mut other = Fixture::new();
    let old = f.link("draft");
    other.link("draft");
    let (r, p) = f.open(trial(1, "alice", None), produced("v1"));
    let (foreign, _) = other.open(trial(1, "alice", None), produced("v1"));
    assert_eq!(r.link.sequence(), foreign.link.sequence());
    assert_eq!(f.report(&foreign), Err(Error::Foreign));
    let mut wrong = r.clone();
    wrong.link = foreign.link;
    assert_eq!(f.report(&wrong), Err(Error::Foreign));
    wrong.link = old;
    assert_eq!(f.report(&wrong), Err(Error::Mismatch));
    wrong.link = f.link("verify");
    assert_eq!(f.report(&wrong), Err(Error::Mismatch));
    f.ev.reader().proofs.borrow_mut().push(p);
    f.report(&r).unwrap();
}

#[test]
fn exact_retry_after_lost_ack_never_rereads_or_duplicates_a_report() {
    let mut f = Fixture::new();
    let initial = f.head.clone();
    let a = trial(1, "alice", None);
    let (r, p) = f.open(a.clone(), produced("v1"));
    f.ev.reader().proofs.borrow_mut().push(p);
    let predecessor = f.head.clone();
    let receipt = f.report(&r).unwrap();
    f.head = receipt.clone();
    f.ev.reader().issue.replace(Some(Issue::Denied));
    assert_eq!(
        f.l.attempt(&initial, a.clone(), &f.ev),
        Ok(r.attempt.clone())
    );
    assert_eq!(
        f.l.report(&predecessor, r.clone(), &f.ev),
        Ok(receipt.clone())
    );
    assert_eq!(f.report(&r), Err(Error::Conflict));
    let mut changed = r.clone();
    changed.link = initial.clone();
    assert_eq!(
        f.l.report(&predecessor, changed, &f.ev),
        Err(Error::Conflict)
    );
    assert_eq!(f.inspect(), Err(Error::Evidence(Issue::Denied)));
    assert_eq!(f.l.history(initial.work()).unwrap().len(), 4);
    let mut new = trial(2, "alice", None);
    new.effect = a.effect;
    assert_eq!(f.attempt(new), Err(Error::Conflict));
    let mut collision = trial(3, "alice", None);
    collision.operation = r.operation;
    assert_eq!(f.attempt(collision), Err(Error::Conflict));
    assert_eq!(
        f.l.attempt(&initial, trial(4, "alice", None), &f.ev),
        Err(Error::Stale)
    );
}

#[test]
fn work_and_method_shape_are_not_interchangeable() {
    let mut f = Fixture::new();
    let old = f.settle(trial(1, "sam", None), produced("v1"));
    f.head = f.l.accept(spec("other")).unwrap();
    assert_eq!(
        f.attempt(trial(2, "reviewer", Some(&old))),
        Err(Error::Foreign)
    );
    let mut a = trial(2, "sam", None);
    a.effect = "effect-1".into();
    assert_eq!(f.attempt(a), Err(Error::Conflict));
    for n in 0..2 {
        let mut bad = spec(&format!("case-{n}"));
        if n == 0 {
            bad.steps.pop();
        } else {
            bad.steps[1].role = "draft".into();
        }
        f.head = f.l.accept(bad).unwrap();
        assert_eq!(f.attempt(trial(3, "sam", None)), Err(Error::Phase));
    }
}

#[test]
fn a_reader_returning_the_wrong_record_cannot_substitute_a_source() {
    let mut f = Fixture::new();
    let (r, mut p) = f.open(trial(1, "author", None), produced("v1"));
    p.source.origin.store = "other".into();
    f.ev.reader().substitute.replace(Some(p));
    assert_eq!(f.report(&r), Err(Error::Mismatch));
    assert_eq!(f.l.find(&r.operation), None);
}

#[test]
fn every_intent_can_still_receive_its_report_at_the_attempt_limit() {
    let mut f = Fixture::new();
    let zero = f.head.clone();
    for n in 1..=128 {
        f.settle(
            trial(n, "author", None),
            Finding::Failed(Failure::Execution),
        );
    }
    let first = f.l.find("try-1").unwrap();
    assert_eq!(f.attempt(trial(129, "author", None)), Err(Error::Capacity));
    assert_eq!(
        f.l.attempt(&zero, trial(1, "author", None), &f.ev),
        Ok(first)
    );
    assert_eq!(f.head.sequence(), 384);
}

#[test]
fn unreserved_last_link_lost_to_another_work_leaves_intent_pending() {
    let mut f = Fixture::new();
    let mut other = spec("other");
    other.origins[0].store = "other".into();
    let mut side = f.l.accept(other.clone()).unwrap();
    let link = |n| Link {
        operation: format!("ordinary-{n}"),
        step: "draft".into(),
        source: Source {
            work: other.work.clone(),
            origin: other.origins[0].clone(),
            position: n,
            version: "saved".into(),
        },
    };
    for n in 1..16384 {
        side = f.l.link(&side, link(n)).unwrap();
    }
    let initial = f.head.clone();
    let a = trial(1, "writer", None);
    f.head = f.attempt(a.clone()).unwrap();
    let last = f.l.link(&side, link(16384)).unwrap();
    let blocked = Link {
        operation: "result".into(),
        step: "draft".into(),
        source: Source {
            work: f.head.work().clone(),
            origin: spec("work").origins[0].clone(),
            position: 1,
            version: "v1".into(),
        },
    };
    assert_eq!(f.l.link(&f.head, blocked), Err(Error::Capacity));
    assert_eq!(f.l.find("result"), None);
    assert_eq!(f.inspect(), Ok(Progress::Pending(f.head.clone())));
    assert_eq!(f.attempt(trial(2, "writer", None)), Err(Error::Phase));
    assert_eq!(f.l.attempt(&initial, a, &f.ev), Ok(f.head.clone()));
    assert_eq!(f.l.link(&side, link(16384)), Ok(last));
}

#[test]
fn later_success_requires_every_report_including_failure() {
    let mut f = Fixture::new();
    f.settle(trial(1, "alice", None), Finding::Failed(Failure::Input));
    let patch = f.settle(trial(2, "writer", None), produced("v1"));
    let earlier = f.ev.reader().proofs.borrow_mut().remove(0);
    let review = trial(3, "tester", Some(&patch));
    assert_eq!(
        f.attempt(review.clone()),
        Err(Error::Evidence(Issue::Missing))
    );
    assert_eq!(f.l.find(&review.operation), None);
    f.ev.reader().proofs.borrow_mut().insert(0, earlier);
    f.settle(review, checked("v1", Verdict::Passed));
    f.ev.reader().proofs.borrow_mut().remove(0);
    assert_eq!(f.inspect(), Err(Error::Evidence(Issue::Missing)));
}

#[test]
fn same_version_different_artifact_fails_at_check_and_reinspection() {
    let mut f = Fixture::new();
    let patch = f.settle(trial(1, "writer", None), produced("v1"));
    let (r, mut p) = f.open(
        trial(2, "tester", Some(&patch)),
        checked("v1", Verdict::Passed),
    );
    let other = Artifact {
        id: "copy".into(),
        version: "v1".into(),
    };
    p.finding = Finding::Checked {
        artifact: other.clone(),
        verdict: Verdict::Passed,
    };
    f.ev.reader().proofs.borrow_mut().push(p);
    assert_eq!(f.report(&r), Err(Error::Mismatch));
    f.ev.reader().proofs.borrow_mut()[1].finding = checked("v1", Verdict::Passed);
    f.head = f.report(&r).unwrap();
    f.ev.reader().now.replace(Some(other));
    assert_eq!(f.inspect(), Err(Error::Outdated));
}

#[test]
fn interleaved_link_uses_current_predecessor_and_original_evidence() {
    let mut f = Fixture::new();
    let initial = f.head.clone();
    let a = trial(1, "writer", None);
    let (r, p) = f.open(a.clone(), produced("v1"));
    f.ev.reader().proofs.borrow_mut().push(p);
    let other = Evidence::new(f.ev.reader().clone());
    assert_eq!(f.l.attempt(&initial, a, &other), Err(Error::Foreign));
    assert_eq!(f.l.report(&r.link, r.clone(), &other), Err(Error::Foreign));
    let current = f.link("draft");
    assert_eq!(f.l.report(&r.link, r.clone(), &f.ev), Err(Error::Stale));
    let result = f.report(&r).unwrap();
    assert_eq!(f.l.report(&current, r.clone(), &other), Err(Error::Foreign));
    assert_eq!(f.l.report(&current, r.clone(), &f.ev), Ok(result.clone()));
    let entries = f.l.history(result.work()).unwrap();
    let Event::Reported(recorded, _) = entries.last().unwrap().event() else {
        panic!()
    };
    assert_eq!(recorded.link, r.link);
    assert_ne!(recorded.link, current);
    assert_eq!(
        View::replay(&result, entries)
            .unwrap()
            .latest("draft")
            .unwrap()
            .operation,
        format!("link-{}", current.sequence())
    );
}

#[test]
fn max_history_reads_one_proof_per_report_not_per_handoff() {
    use std::cell::Cell;
    struct Meter {
        proofs: RefCell<Vec<Proof>>,
        reads: Cell<usize>,
    }
    impl Reader for Meter {
        fn read(&self, s: &Source) -> Result<Proof, Issue> {
            self.reads.set(self.reads.get() + 1);
            self.proofs
                .borrow()
                .get(s.position as usize - 1)
                .cloned()
                .ok_or(Issue::Missing)
        }
        fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
            Err(Issue::Missing)
        }
    }
    let a = spec("worst");
    let mut ledger = Ledger::new(a.work.scope.clone()).unwrap();
    let mut head = ledger.accept(a.clone()).unwrap();
    let meter = Evidence::new(Meter {
        proofs: RefCell::default(),
        reads: Cell::default(),
    });
    let item = |n| Link {
        operation: format!("record-{n}"),
        step: "draft".into(),
        source: Source {
            work: a.work.clone(),
            origin: a.origins[0].clone(),
            position: n,
            version: format!("source-{n}"),
        },
    };
    for n in 1..=128 {
        let start = trial(n, "writer", None);
        let attempt = ledger.attempt(&head, start.clone(), &meter).unwrap();
        let data = item(n as u64);
        let link = ledger.link(&attempt, data.clone()).unwrap();
        meter.reader().proofs.borrow_mut().push(Proof {
            source: data.source,
            attempt: attempt.clone(),
            actor: start.actor,
            effect: start.effect,
            subject: None,
            finding: Finding::Failed(Failure::Input),
        });
        head = ledger
            .report(
                &link,
                Report {
                    operation: format!("report-{n}"),
                    attempt,
                    link: link.clone(),
                },
                &meter,
            )
            .unwrap();
    }
    let cut = head.clone();
    for n in 129..=16384 {
        head = ledger.link(&head, item(n)).unwrap();
    }
    let entries = ledger.history(&a.work).unwrap();
    assert_eq!(entries.len(), 16641);
    let view = View::replay(&head, entries).unwrap();
    assert_eq!(
        view.progress(),
        &Progress::Observed(cut, Finding::Failed(Failure::Input))
    );
    assert_eq!(meter.reader().reads.replace(0), 128);
    assert_eq!(ledger.inspect(&head, &meter).unwrap(), *view.progress());
    assert_eq!(meter.reader().reads.get(), 128);
}

#[test]
fn competing_intents_on_one_head_only_one_wins() {
    use std::sync::{Barrier, Mutex};
    struct Empty;
    impl Reader for Empty {
        fn read(&self, _: &Source) -> Result<Proof, Issue> {
            Err(Issue::Busy)
        }
        fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
            Err(Issue::Busy)
        }
    }
    let f = Fixture::new();
    let shared = Mutex::new(f.l);
    let source = Evidence::new(Empty);
    let gate = Barrier::new(2);
    let begin = |n| {
        gate.wait();
        shared
            .lock()
            .unwrap()
            .attempt(&f.head, trial(n, "same", None), &source)
    };
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| begin(1));
        let b = s.spawn(|| begin(2));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|x| x.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|x| **x == Err(Error::Stale)).count(),
        1
    );
    assert_eq!(
        shared
            .into_inner()
            .unwrap()
            .history(f.head.work())
            .unwrap()
            .len(),
        2
    );
}
