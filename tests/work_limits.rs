use loushang::harnesswork::*;
use std::sync::{Barrier, Mutex};
use std::thread;

fn scope() -> Scope {
    Scope {
        product: "report".into(),
        workspace: "project".into(),
    }
}
fn origin(name: &str) -> Origin {
    Origin {
        store: "local".into(),
        session: name.into(),
        branch: "main".into(),
    }
}
fn admission(id: &str) -> Admission {
    Admission {
        operation: format!("open-{id}"),
        work: WorkId {
            scope: scope(),
            id: id.into(),
        },
        target: "audit".into(),
        revision: 2,
        batch: id.into(),
        method: "review".into(),
        method_revision: 5,
        binding: format!("contract-{id}"),
        steps: vec![Step {
            id: "read".into(),
            role: "reviewer".into(),
        }],
        origins: vec![origin("source")],
    }
}
fn reference(a: &Admission, pos: u64) -> Link {
    Link {
        operation: format!("event-{}-{pos}", a.work.id),
        step: "read".into(),
        source: Source {
            work: a.work.clone(),
            origin: origin("source"),
            position: pos,
            version: format!("record-{pos}"),
        },
    }
}

#[test]
fn source_order_is_local_but_position_ownership_is_global() {
    let mut ledger = Ledger::new(scope()).unwrap();
    let a = admission("one");
    let b = admission("two");
    let cut_a = ledger.accept(a.clone()).unwrap();
    let cut_b = ledger.accept(b.clone()).unwrap();
    let next = ledger.link(&cut_a, reference(&a, 80)).unwrap();
    assert_eq!(ledger.link(&cut_b, reference(&b, 80)), Err(Error::Conflict));
    let earlier = ledger.link(&cut_b, reference(&b, 10)).unwrap();
    assert_eq!(earlier.sequence(), 1);
    assert_eq!(ledger.link(&next, reference(&a, 79)), Err(Error::Stale));
    assert!(ledger.link(&earlier, reference(&b, 79)).is_ok());
}

#[test]
fn full_ledger_preserves_indexes_and_history() {
    let mut ledger = Ledger::new(scope()).unwrap();
    let a = admission("odd");
    let b = admission("even");
    let mut odd = ledger.accept(a.clone()).unwrap();
    let mut even = ledger.accept(b.clone()).unwrap();
    let before = odd.clone();
    for n in 1..=8191 {
        odd = ledger.link(&odd, reference(&a, 2 * n - 1)).unwrap();
        even = ledger.link(&even, reference(&b, 2 * n)).unwrap();
    }
    odd = ledger.link(&odd, reference(&a, 16383)).unwrap();
    let prior = even.clone();
    even = ledger.link(&even, reference(&b, 16384)).unwrap();
    for (input, head, pos) in [(&a, &odd, 16385), (&b, &even, 16386)] {
        let rejected = reference(input, pos);
        assert_eq!(ledger.link(head, rejected.clone()), Err(Error::Capacity));
        assert_eq!(ledger.find(&rejected.operation), None);
        let history = ledger.history(&input.work).unwrap();
        assert_eq!(history.len(), 8193);
        let v = View::replay(head, history).unwrap();
        assert_eq!(v.head().sequence(), 8192);
        assert_eq!(v.latest("read").unwrap().source.position, pos - 2);
        for e in history {
            let operation = match e.event() {
                Event::Accepted(spec) => &spec.operation,
                Event::Linked(link) => &link.operation,
                _ => panic!("unexpected event"),
            };
            assert_eq!(ledger.find(operation).as_ref(), Some(e.receipt()));
        }
    }
    assert_eq!(ledger.link(&prior, reference(&b, 16384)), Ok(even));
    let first = ledger.link(&before, reference(&a, 1)).unwrap();
    assert_eq!(first.sequence(), 1);
    assert_eq!(ledger.accept(a), Ok(before));
    assert!(ledger.accept(admission("new-work")).is_ok());
}

#[test]
fn one_new_operation_wins_under_host_lock() {
    let mut ledger = Ledger::new(scope()).unwrap();
    let mut a = admission("race");
    a.origins.push(origin("other"));
    let cut = ledger.accept(a.clone()).unwrap();
    let left = reference(&a, 1);
    let mut right = reference(&a, 2);
    right.source.origin = origin("other");
    let start = Barrier::new(2);
    let shared = Mutex::new(ledger);
    let outcomes = thread::scope(|s| {
        let tasks = [&left, &right].map(|input| {
            s.spawn(|| {
                start.wait();
                shared.lock().unwrap().link(&cut, input.clone())
            })
        });
        tasks.map(|h| h.join().unwrap())
    });
    let mut ledger = shared.into_inner().unwrap();
    let (winner, loser, receipt) = match outcomes {
        [Ok(r), Err(Error::Stale)] => (left, right, r),
        [Err(Error::Stale), Ok(r)] => (right, left, r),
        bad => panic!("unexpected results: {bad:?}"),
    };
    assert_eq!(receipt.sequence(), 1);
    assert_eq!(ledger.find(&loser.operation), None);
    assert_eq!(ledger.link(&cut, winner), Ok(receipt.clone()));
    let second = ledger.link(&receipt, loser).unwrap();
    assert_eq!(second.sequence(), 2);
    let records = ledger.history(&a.work).unwrap();
    assert_eq!(
        View::replay(&receipt, &records[..2]).unwrap().head(),
        &receipt
    );
    assert!(matches!(
        View::replay(&receipt, records),
        Err(Error::History)
    ));
}

#[test]
fn excess_origins_dont_reserve_an_operation() {
    let mut ledger = Ledger::new(scope()).unwrap();
    let mut a = admission("bounded");
    a.origins = (0..129).map(|i| origin(&format!("s{i}"))).collect();
    assert_eq!(ledger.accept(a.clone()), Err(Error::Invalid));
    assert!(ledger.find(&a.operation).is_none());
    a.origins.pop();
    assert!(ledger.accept(a).is_ok());
}
