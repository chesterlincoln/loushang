use loushang::harnesswork::*;

fn scope() -> Scope {
    Scope {
        product: "coding".into(),
        workspace: "repo".into(),
    }
}
fn origin(session: &str) -> Origin {
    Origin {
        store: "store-v1".into(),
        session: session.into(),
        branch: "main".into(),
    }
}
fn admission(id: &str) -> Admission {
    Admission {
        operation: format!("admit-{id}"),
        work: WorkId {
            scope: scope(),
            id: id.into(),
        },
        target: "feature".into(),
        revision: 3,
        batch: format!("batch-{id}"),
        method: "develop".into(),
        method_revision: 7,
        binding: format!("snapshot-{id}"),
        steps: vec![
            Step {
                id: "develop".into(),
                role: "writer".into(),
            },
            Step {
                id: "check".into(),
                role: "reader".into(),
            },
        ],
        origins: vec![
            origin("a"),
            origin("b"),
            Origin {
                branch: "fork".into(),
                ..origin("a")
            },
        ],
    }
}
fn link(a: &Admission, op: &str, stream: usize, pos: u64) -> Link {
    Link {
        operation: op.into(),
        step: a.steps[stream % 2].id.clone(),
        source: Source {
            work: a.work.clone(),
            origin: a.origins[stream].clone(),
            position: pos,
            version: format!("ref-{op}"),
        },
    }
}
fn accepted() -> (Ledger, Admission, Receipt) {
    let mut ledger = Ledger::new(scope()).unwrap();
    let a = admission("one");
    let first = ledger.accept(a.clone()).unwrap();
    (ledger, a, first)
}

#[test]
fn frozen_versions_and_interleaved_origins_survive_writer() {
    let (mut ledger, mut a, first) = accepted();
    assert_eq!(first.sequence(), 0);
    assert_eq!(first.work(), &a.work);
    let before = ledger.history(&a.work).unwrap().to_owned();
    assert!(
        View::replay(&first, &before)
            .unwrap()
            .latest("develop")
            .is_none()
    );
    let l1 = link(&a, "first", 0, 41);
    let l2 = link(&a, "second", 1, 1);
    let l3 = link(&a, "third", 2, 1);
    let r1 = ledger.link(&first, l1.clone()).unwrap();
    let r2 = ledger.link(&r1, l2.clone()).unwrap();
    let r3 = ledger.link(&r2, l3.clone()).unwrap();
    let entries = ledger.history(&a.work).unwrap().to_vec();
    drop(ledger);
    a.revision = 99;
    a.method_revision = 8;
    a.steps.swap(0, 1);
    let v = View::replay(&r3, &entries).unwrap();
    assert_eq!(v.admission(), &admission("one"));
    assert_eq!(v.head().sequence(), 3);
    assert_eq!(v.latest("develop"), Some(&l3));
    assert_eq!(v.latest("check"), Some(&l2));
    assert!(v.latest("missing").is_none());
    assert_eq!(entries[1].event(), &Event::Linked(l1));
    assert_eq!(entries[2].receipt(), &r2);
    assert_eq!(View::replay(&first, &before).unwrap().head(), &first);
}

#[test]
fn lost_receipts_retry_only_the_same_command() {
    let (mut ledger, a, zero) = accepted();
    let l = link(&a, "origin", 0, 24);
    let one = ledger.link(&zero, l.clone()).unwrap();
    let two = ledger.link(&one, link(&a, "later", 1, 4)).unwrap();
    assert_eq!(ledger.find("missing"), None);
    assert_eq!(ledger.find(&a.operation), Some(zero.clone()));
    assert_eq!(ledger.find("origin"), Some(one.clone()));
    assert_eq!(ledger.accept(a.clone()), Ok(zero.clone()));
    assert_eq!(ledger.link(&zero, l.clone()), Ok(one.clone()));
    assert_eq!(ledger.link(&two, l.clone()), Err(Error::Conflict));
    let mut changed = l;
    changed.source.version = "other".into();
    assert_eq!(ledger.link(&zero, changed), Err(Error::Conflict));
    assert_eq!(
        ledger.link(&two, link(&a, &a.operation, 0, 25)),
        Err(Error::Conflict)
    );
    let mut another = admission("two");
    another.operation = "later".into();
    assert_eq!(ledger.accept(another), Err(Error::Conflict));
    assert_eq!(ledger.history(&a.work).unwrap().len(), 3);
}

#[test]
fn admission_detects_full_payload_changes() {
    let (mut ledger, a, zero) = accepted();
    let changes: [fn(&mut Admission); 10] = [
        |v| v.work.id = "two".into(),
        |v| v.revision += 1,
        |v| v.method_revision += 1,
        |v| v.method = "another".into(),
        |v| v.target = "another".into(),
        |v| v.batch = "new".into(),
        |v| v.binding = "edited".into(),
        |v| v.origins.swap(0, 1),
        |v| v.steps.swap(0, 1),
        |v| v.steps[0].role = "changed".into(),
    ];
    for change in changes {
        let mut other = a.clone();
        change(&mut other);
        assert_eq!(ledger.accept(other), Err(Error::Conflict));
    }
    let mut other = admission("two");
    other.batch = a.batch.clone();
    assert_eq!(ledger.accept(other), Err(Error::Conflict));
    let mut other = admission("three");
    other.work = a.work.clone();
    assert_eq!(ledger.accept(other), Err(Error::Conflict));
    assert_eq!(ledger.find("admit-two"), None);
    assert_eq!(ledger.find("admit-three"), None);
    assert_eq!(ledger.accept(a), Ok(zero));
}

#[test]
fn new_batch_keeps_old_work_and_cannot_relabel_its_source() {
    let (mut ledger, a, zero) = accepted();
    let one = ledger.link(&zero, link(&a, "source", 0, 10)).unwrap();
    let mut b = admission("two");
    b.revision += 1;
    b.method_revision += 1;
    let second = ledger.accept(b.clone()).unwrap();
    assert_eq!(
        ledger.link(&second, link(&a, "cross", 0, 11)),
        Err(Error::Foreign)
    );
    assert_eq!(
        ledger.link(&second, link(&b, "renamed", 0, 10)),
        Err(Error::Conflict)
    );
    let two = ledger.link(&second, link(&b, "new", 0, 11)).unwrap();
    let old = View::replay(&one, ledger.history(&a.work).unwrap()).unwrap();
    let new = View::replay(&two, ledger.history(&b.work).unwrap()).unwrap();
    assert_eq!(old.admission(), &a);
    assert_eq!(new.admission(), &b);
    assert_ne!(old.head(), new.head());
}

#[test]
fn reject_cross_target_or_scope_and_unknown_source() {
    let (mut ledger, a, zero) = accepted();
    let mut b = admission("two");
    b.target = "independent".into();
    let other = ledger.accept(b.clone()).unwrap();
    assert_eq!(ledger.link(&zero, link(&b, "x", 0, 1)), Err(Error::Foreign));
    for wrong in [
        Scope {
            product: "research".into(),
            ..scope()
        },
        Scope {
            workspace: "copy".into(),
            ..scope()
        },
    ] {
        b.work.scope = wrong;
        assert_eq!(ledger.accept(b.clone()), Err(Error::Scope));
        assert_eq!(ledger.history(&b.work), Err(Error::Scope));
        assert_eq!(ledger.link(&other, link(&b, "x", 0, 1)), Err(Error::Scope));
    }
    for o in [
        origin("third"),
        Origin {
            store: "moved".into(),
            ..origin("a")
        },
        Origin {
            branch: "other".into(),
            ..origin("b")
        },
    ] {
        let mut l = link(&a, "x", 0, 1);
        l.source.origin = o;
        assert_eq!(ledger.link(&zero, l), Err(Error::Foreign));
    }
    let mut l = link(&a, "x", 0, 1);
    l.step = "unscheduled".into();
    assert_eq!(ledger.link(&zero, l), Err(Error::UnknownStep));
    assert_eq!(ledger.find("x"), None);
    assert_eq!(ledger.history(&a.work).unwrap().len(), 1);
    assert_eq!(
        ledger.history(&admission("no").work),
        Err(Error::UnknownWork)
    );
}

#[test]
fn competing_heads_and_per_origin_order() {
    let (mut ledger, a, zero) = accepted();
    let first = ledger.link(&zero, link(&a, "a", 0, 20)).unwrap();
    let next = link(&a, "b", 1, 20);
    assert_eq!(ledger.link(&zero, next.clone()), Err(Error::Stale));
    assert!(ledger.find("b").is_none());
    let second = ledger.link(&first, next).unwrap();
    assert_eq!(
        ledger.link(&second, link(&a, "old", 0, 19)),
        Err(Error::Stale)
    );
    assert_eq!(
        ledger.link(&second, link(&a, "alias", 0, 20)),
        Err(Error::Conflict)
    );
    let third = ledger.link(&second, link(&a, "c", 0, u64::MAX)).unwrap();
    assert_eq!(third.sequence(), 3);
}

#[test]
fn no_partial_or_mixed_replay() {
    let (mut ledger, a, zero) = accepted();
    let first = ledger.link(&zero, link(&a, "a", 0, 1)).unwrap();
    let cut = ledger.link(&first, link(&a, "b", 0, 2)).unwrap();
    let b = admission("two");
    ledger.accept(b.clone()).unwrap();
    let h = ledger.history(&a.work).unwrap();
    let (mut foreign, _, other) = accepted();
    let foreign_one = foreign.link(&other, link(&a, "a", 0, 1)).unwrap();
    assert_ne!(other, zero);
    assert_eq!(
        foreign.link(&first, link(&a, "f", 1, 1)),
        Err(Error::Foreign)
    );
    for bad in [
        &h[0..0],
        &h[1..],
        &h[..2],
        &[h[0].clone(), h[2].clone()],
        &[h[0].clone(), h[0].clone(), h[2].clone()],
        &[h[1].clone(), h[0].clone(), h[2].clone()],
        &[
            ledger.history(&b.work).unwrap()[0].clone(),
            h[1].clone(),
            h[2].clone(),
        ],
        &[
            h[0].clone(),
            foreign.history(&a.work).unwrap()[1].clone(),
            h[2].clone(),
        ],
    ] {
        assert!(matches!(View::replay(&cut, bad), Err(Error::History)));
    }
    assert!(matches!(
        View::replay(&foreign_one, &h[..2]),
        Err(Error::History)
    ));
    assert!(matches!(View::replay(&first, h), Err(Error::History)));
    assert!(View::replay(&cut, h).is_ok());
}

#[test]
fn bounded_inputs_and_no_partial_registration() {
    let mut ledger = Ledger::new(scope()).unwrap();
    let a = admission("first");
    let invalid: [fn(&mut Admission); 10] = [
        |x| x.revision = 0,
        |x| x.method_revision = 0,
        |x| x.steps.clear(),
        |x| x.origins.clear(),
        |x| x.steps.push(x.steps[0].clone()),
        |x| x.origins.push(x.origins[0].clone()),
        |x| x.steps[1].role.clear(),
        |x| x.target = "a".repeat(129),
        |x| x.binding = "private data".into(),
        |x| x.origins[0].store = "-bad".into(),
    ];
    for change in invalid {
        let mut b = a.clone();
        change(&mut b);
        assert_eq!(ledger.accept(b), Err(Error::Invalid));
        assert!(ledger.find(&a.operation).is_none());
    }
    let mut b = a;
    b.target = "x".repeat(128);
    b.steps = (0..128)
        .map(|i| Step {
            id: format!("s{i}"),
            role: "writer".into(),
        })
        .collect();
    b.origins = (0..128).map(|i| origin(&format!("session{i}"))).collect();
    b.steps.push(Step {
        id: "too-many".into(),
        role: "writer".into(),
    });
    assert_eq!(ledger.accept(b.clone()), Err(Error::Invalid));
    b.steps.pop();
    let cut = ledger.accept(b.clone()).unwrap();
    let mut bad = link(&b, "event", 0, 0);
    assert_eq!(ledger.link(&cut, bad.clone()), Err(Error::Invalid));
    bad.source.position = 1;
    bad.source.version.clear();
    assert_eq!(ledger.link(&cut, bad), Err(Error::Invalid));
    assert_eq!(ledger.history(&b.work).unwrap().len(), 1);
}

#[test]
fn full_ledger_keeps_original_receipts() {
    let (mut ledger, a, first) = accepted();
    for n in 1..256 {
        ledger.accept(admission(&format!("w{n}"))).unwrap();
    }
    assert_eq!(ledger.accept(admission("overflow")), Err(Error::Capacity));
    assert_eq!(ledger.accept(a.clone()), Ok(first.clone()));
    assert_eq!(
        ledger
            .link(&first, link(&a, "event", 0, 1))
            .unwrap()
            .sequence(),
        1
    );
}

#[test]
fn product_binds_real_candidate_before_template_revision() {
    use loushang::method::{Check, Duty, Gate, Method, Role, Stage, Support};
    let mut method = Method {
        id: "inspect".into(),
        revision: 1,
        purpose: "复核资料".into(),
        roles: vec![
            Role {
                id: "produce".into(),
                duty: Duty::Produce,
                responsibility: "汇总".into(),
            },
            Role {
                id: "review".into(),
                duty: Duty::Review,
                responsibility: "核对".into(),
            },
        ],
        stages: vec![
            Stage {
                id: "verify".into(),
                role: "review".into(),
                after: vec!["compile".into()],
                gates: vec![Gate {
                    artifact: "source".into(),
                    check: Check {
                        criterion: "origin".into(),
                        evidence: "record".into(),
                    },
                }],
                ..Default::default()
            },
            Stage {
                id: "compile".into(),
                role: "produce".into(),
                outputs: vec!["source".into()],
                ..Default::default()
            },
        ],
    };
    let support = [
        Support {
            role: "produce".into(),
            duty: Duty::Produce,
            checks: vec![],
            constraints: vec![],
            capabilities: vec![],
        },
        Support {
            role: "review".into(),
            duty: Duty::Review,
            checks: vec![Check {
                criterion: "origin".into(),
                evidence: "record".into(),
            }],
            constraints: vec![],
            capabilities: vec![],
        },
    ];
    let candidate = method.compile(&support).unwrap();
    let mut a = admission("real");
    a.method = candidate.definition().id.clone();
    a.method_revision = candidate.definition().revision;
    a.steps = candidate
        .stages()
        .map(|s| Step {
            id: s.id.clone(),
            role: s.role.clone(),
        })
        .collect();
    let mut ledger = Ledger::new(scope()).unwrap();
    let cut = ledger.accept(a.clone()).unwrap();
    method.revision = 2;
    method.stages[1].id = "new".into();
    method.stages[0].after = vec!["new".into()];
    let revised = candidate.revise(&method, &support).unwrap();
    let mut incompatible = link(&a, "wrong", 0, 5);
    incompatible.step = revised.stages().next().unwrap().id.clone();
    assert_eq!(ledger.link(&cut, incompatible), Err(Error::UnknownStep));
    let first = ledger.link(&cut, link(&a, "ok", 0, 5)).unwrap();
    let v = View::replay(&first, ledger.history(&a.work).unwrap()).unwrap();
    assert_eq!(v.admission().method, "inspect");
    assert_eq!(v.admission().method_revision, 1);
    assert_eq!(
        v.admission().steps[0],
        Step {
            id: "compile".into(),
            role: "produce".into()
        }
    );
    assert_eq!(
        v.admission().steps[1],
        Step {
            id: "verify".into(),
            role: "review".into()
        }
    );
    assert_eq!(v.latest("compile").unwrap().source.position, 5);
}
