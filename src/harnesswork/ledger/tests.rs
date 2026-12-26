use super::*;
use crate::harnesswork::{Source, Step};

fn admission() -> Admission {
    let scope = Scope {
        product: "p".into(),
        workspace: "w".into(),
    };
    Admission {
        operation: "accept".into(),
        work: WorkId {
            scope,
            id: "run".into(),
        },
        target: "goal".into(),
        revision: 1,
        batch: "b".into(),
        method: "repair".into(),
        method_revision: 1,
        binding: "snapshot".into(),
        steps: vec![Step {
            id: "read".into(),
            role: "reader".into(),
        }],
        origins: vec![Origin {
            store: "s".into(),
            session: "a".into(),
            branch: "root".into(),
        }],
    }
}

fn link(a: &Admission, pos: u64) -> Link {
    Link {
        operation: format!("link-{pos}"),
        step: a.steps[0].id.clone(),
        source: Source {
            work: a.work.clone(),
            origin: a.origins[0].clone(),
            position: pos,
            version: "v".into(),
        },
    }
}

// 从原始顺序事件独立还原所有索引，检查拒绝不会留下“幽灵”条目。
fn verify_indexes(ledger: &Ledger) {
    let mut operations = BTreeMap::new();
    let mut positions = BTreeSet::new();
    let mut batches = BTreeSet::new();
    let mut effects = BTreeSet::new();
    for (key, h) in &ledger.works {
        let mut last = BTreeMap::new();
        let mut steps = BTreeSet::new();
        let mut actions = Vec::new();
        for (i, e) in h.entries.iter().enumerate() {
            assert_eq!(e.receipt.work.id, *key);
            assert_eq!(e.receipt.sequence, i as u64);
            let op = match e.event() {
                Event::Accepted(a) => {
                    assert_eq!(i, 0);
                    assert!(batches.insert((a.target.clone(), a.batch.clone())));
                    last.extend(a.origins.iter().cloned().map(|o| (o, 0)));
                    steps.extend(a.steps.iter().map(|s| s.id.clone()));
                    &a.operation
                }
                Event::Linked(l) => {
                    assert_ne!(i, 0);
                    assert!(positions.insert((l.source.origin.clone(), l.source.position)));
                    let previous = last.get_mut(&l.source.origin).unwrap();
                    assert!(*previous < l.source.position);
                    *previous = l.source.position;
                    &l.operation
                }
                Event::Attempted(a) => {
                    assert!(effects.insert(a.effect.clone()));
                    actions.push(i);
                    &a.operation
                }
                Event::Reported(r, _) => {
                    actions.push(i);
                    &r.operation
                }
            };
            assert!(operations.insert(op.clone(), e.receipt.clone()).is_none());
        }
        assert_eq!(actions, h.actions);
        assert_eq!(h.reader.is_some(), !actions.is_empty());
        assert_eq!(last, h.last);
        assert_eq!(steps, h.steps);
    }
    assert_eq!(ledger.effects, effects);
    assert_eq!(ledger.operations, operations);
    assert_eq!(ledger.positions, positions);
    assert_eq!(ledger.batches, batches);
}

#[test]
fn rejected_commands_do_not_mutate_indexes() {
    let a = admission();
    let mut ledger = Ledger::new(a.work.scope.clone()).unwrap();
    let zero = ledger.accept(a.clone()).unwrap();
    let mut b = a.clone();
    b.work.id = "two".into();
    b.operation = "accept-again".into();
    assert_eq!(ledger.accept(b.clone()), Err(Error::Conflict));
    verify_indexes(&ledger);
    b.batch = "next".into();
    let other = ledger.accept(b.clone()).unwrap();
    let one = ledger.link(&zero, link(&a, 4)).unwrap();
    let mut collision = link(&b, 4);
    collision.operation = "reuse".into();
    assert_eq!(ledger.link(&other, collision), Err(Error::Conflict));
    verify_indexes(&ledger);
    let snapshot = ledger.history(&a.work).unwrap().to_vec();
    assert_eq!(ledger.link(&zero, link(&a, 5)), Err(Error::Stale));
    assert_eq!(ledger.link(&one, link(&a, 3)), Err(Error::Stale));
    let mut missing = link(&a, 5);
    missing.step = "typo".into();
    assert_eq!(ledger.link(&one, missing), Err(Error::UnknownStep));
    assert_eq!(ledger.history(&a.work).unwrap(), snapshot);
    verify_indexes(&ledger);
    ledger.link(&one, link(&a, 5)).unwrap();
    verify_indexes(&ledger);
}

#[test]
fn oversized_spare_capacity_is_not_retained() {
    let mut a = admission();
    let mut change = link(&a, 1);
    let mut scope = a.work.scope.clone();
    scope.product.reserve(65536);
    a.work.id.reserve(65536);
    a.steps.reserve(4096);
    a.steps[0].role.reserve(65536);
    a.origins.reserve(4096);
    change.operation.reserve(65536);
    change.source.version.reserve(65536);
    let mut ledger = Ledger::new(scope).unwrap();
    let zero = ledger.accept(a).unwrap();
    ledger.link(&zero, change).unwrap();
    let entries = ledger.history(zero.work()).unwrap();
    let Event::Accepted(spec) = entries[0].event() else {
        panic!()
    };
    let Event::Linked(l) = entries[1].event() else {
        panic!()
    };
    assert!(ledger.scope.product.capacity() < 65536);
    assert!(spec.work.id.capacity() < 65536);
    assert!(spec.steps.capacity() < 4096);
    assert!(spec.steps[0].role.capacity() < 65536);
    assert!(spec.origins.capacity() < 4096);
    assert!(l.operation.capacity() < 65536);
    assert!(l.source.version.capacity() < 65536);
    assert!(ledger.operations.keys().all(|k| k.capacity() < 65536));
}

use crate::harnesswork::attempts::{
    Attempt, Evidence, Failure, Finding, Issue, Progress, Proof, Reader, Report,
};
use std::cell::Cell;

#[derive(Default)]
struct ReaderStub {
    proof: Cell<Option<Proof>>,
}
impl Reader for ReaderStub {
    fn read(&self, _: &Source) -> Result<Proof, Issue> {
        self.proof.take().ok_or(Issue::Busy)
    }
    fn current(&self, _: &WorkId) -> Result<crate::harnesswork::attempts::Artifact, Issue> {
        Err(Issue::Missing)
    }
}
fn pair() -> Admission {
    let mut spec = admission();
    spec.steps.push(Step {
        id: "check".into(),
        role: "tester".into(),
    });
    spec
}
fn start() -> Attempt {
    Attempt {
        operation: "attempt".into(),
        step: "read".into(),
        actor: "alice".into(),
        effect: "effect".into(),
        subject: None,
    }
}

#[test]
fn rejected_intent_leaves_no_reader_or_effect_and_report_is_atomic() {
    let spec = pair();
    let mut ledger = Ledger::new(spec.work.scope.clone()).unwrap();
    let zero = ledger.accept(spec.clone()).unwrap();
    let wrong = Evidence::new(ReaderStub::default());
    let source = Evidence::new(ReaderStub::default());
    let mut bad = start();
    bad.step = "check".into();
    assert_eq!(ledger.attempt(&zero, bad, &wrong), Err(Error::Phase));
    verify_indexes(&ledger);
    let mut a = start();
    a.actor.reserve(65536);
    a.effect.reserve(65536);
    let intent = ledger.attempt(&zero, a, &source).unwrap();
    verify_indexes(&ledger);
    assert!(ledger.effects.first().unwrap().capacity() < 1024);
    let history = &ledger.works["run"];
    assert!(Arc::ptr_eq(
        history.reader.as_ref().unwrap(),
        &source.identity
    ));
    let Event::Attempted(saved) = history.entries[1].event() else {
        panic!()
    };
    assert!(saved.actor.capacity() < 1024);
    let data = link(&spec, 1);
    let head = ledger.link(&intent, data.clone()).unwrap();
    let mut report = Report {
        operation: "complete".into(),
        attempt: intent.clone(),
        link: head.clone(),
    };
    report.operation.reserve(65536);
    assert_eq!(
        ledger.report(&head, report.clone(), &source),
        Err(Error::Evidence(Issue::Busy))
    );
    verify_indexes(&ledger);
    let make_proof = || Proof {
        source: data.source.clone(),
        attempt: intent.clone(),
        actor: start().actor,
        effect: start().effect,
        subject: None,
        finding: Finding::Failed(Failure::Execution),
    };
    source.reader().proof.set(Some(make_proof()));
    let end = ledger.report(&head, report, &source).unwrap();
    let Event::Reported(r, _) = ledger.history(&spec.work).unwrap()[3].event() else {
        panic!()
    };
    assert!(r.operation.capacity() < 1024);
    verify_indexes(&ledger);
    source.reader().proof.set(Some(make_proof()));
    assert_eq!(
        ledger.inspect(&end, &source),
        Ok(Progress::Observed(
            end.clone(),
            Finding::Failed(Failure::Execution)
        ))
    );
}
