use super::*;

fn writing(op: &str) -> Attempt {
    Attempt {
        operation: op.into(),
        step: "implement".into(),
        actor: "producer".into(),
        effect: format!("write-{op}"),
        subject: None,
    }
}

#[test]
fn final_slot_is_protected_from_competing_work_and_ordinary_links() {
    let (mut host, head, records) = admitted().unwrap();
    let (mut side, other) = add_work(&mut host, head.work().scope.clone(), 2).unwrap();
    for n in 1..16384 {
        side = host
            .note(&side, &format!("ordinary-{n}"), "implement")
            .unwrap();
    }
    let a = writing("last");
    let intent = host.attempt(&head, a.clone(), &records).unwrap();
    assert_eq!(host.attempt(&head, a.clone(), &records), Ok(intent.clone()));
    assert_eq!(
        host.attempt(&side, writing("race"), &other),
        Err(Error::Capacity)
    );
    assert_eq!(host.note(&side, "extra", "implement"), Err(Error::Capacity));
    let failure = Finding::Failed(Failure::Execution);
    assert_eq!(
        host.link_result(&intent, failure.clone(), &records),
        Err(Error::Phase)
    );
    host.claim(&intent).unwrap();
    assert_eq!(host.claim(&intent), Err(Error::Phase));
    assert_eq!(
        host.link_result(&intent, failure.clone(), &other),
        Err(Error::Foreign)
    );
    assert_eq!(
        host.note(&intent, "same-step", "implement"),
        Err(Error::Capacity)
    );
    records.reader().awaiting_confirmation.set(true);
    assert_eq!(
        host.link_result(&intent, failure.clone(), &records),
        Err(Error::Evidence(Issue::Unconfirmed))
    );
    records.reader().awaiting_confirmation.set(false);
    assert_eq!(host.note(&side, "extra", "implement"), Err(Error::Capacity));
    let r = host
        .link_result(&intent, failure.clone(), &records)
        .unwrap();
    assert_eq!(host.link_result(&intent, failure, &records), Ok(r.clone()));
    records.reader().awaiting_confirmation.set(true);
    assert_eq!(
        host.report(&r.link, r.clone(), &records),
        Err(Error::Evidence(Issue::Unconfirmed))
    );
    assert_eq!(
        host.inspect(&r.link, &records),
        Ok(Progress::Pending(intent.clone()))
    );
    records.reader().awaiting_confirmation.set(false);
    let settled = host.report(&r.link, r.clone(), &records).unwrap();
    assert_eq!(
        host.report(&r.link, r.clone(), &records),
        Ok(settled.clone())
    );
    assert_eq!(
        host.attempt(&settled, writing("next"), &records),
        Err(Error::Capacity)
    );
    assert_eq!(host.note(&side, "extra", "implement"), Err(Error::Capacity));
    assert_eq!(host.find("race"), None);
}

#[test]
fn same_name_different_work_and_wrong_output_are_rejected_by_adapter() {
    let (mut host, head, records) = admitted().unwrap();
    let product = records.reader();
    product
        .versions
        .borrow_mut()
        .insert("v1".into(), "sample".into());
    let mut artifact = Artifact {
        id: "patch".into(),
        version: "v1".into(),
    };
    product.output.replace(Some(artifact.clone()));
    assert_eq!(product.current(head.work()), Ok(artifact.clone()));
    let mut foreign = head.work().clone();
    foreign.id = "other".into();
    assert_eq!(product.current(&foreign), Err(Issue::Denied));
    artifact.id = "wrong".into();
    product.output.replace(Some(artifact.clone()));
    assert_eq!(product.current(head.work()), Err(Issue::Corrupt));
    let a = writing("fake");
    let intent = host.attempt(&head, a.clone(), &records).unwrap();
    host.claim(&intent).unwrap();
    assert_eq!(
        host.link_result(&intent, Finding::Produced(artifact.clone()), &records),
        Err(Error::Evidence(Issue::Corrupt))
    );
    assert_eq!(host.history(head.work()).unwrap().len(), 2);
    assert!(product.records.borrow().is_empty());
    let mut good = artifact.clone();
    good.id = "patch".into();
    product.output.replace(Some(good.clone()));
    let r = host
        .link_result(&intent, Finding::Produced(good), &records)
        .unwrap();
    // 已登记的原记录若被破坏，正式上报仍须失败。
    product.records.borrow_mut()[0].0.finding = Finding::Produced(artifact);
    assert_eq!(
        host.report(&r.link, r.clone(), &records),
        Err(Error::Evidence(Issue::Corrupt))
    );
    assert_eq!(
        host.inspect(&r.link, &records),
        Ok(Progress::Pending(intent))
    );
}

fn linked(host: &Host, r: &Receipt) -> Link {
    let entry = &host.history(r.work()).unwrap()[r.sequence() as usize];
    assert_eq!(entry.receipt(), r);
    let Event::Linked(link) = entry.event() else {
        panic!()
    };
    link.clone()
}

#[test]
fn same_work_step_note_before_and_after_result_keeps_the_original_record() {
    let (mut host, head, product) = admitted().unwrap();
    let intent = host.attempt(&head, writing("first"), &product).unwrap();
    host.claim(&intent).unwrap();
    let before = host.note(&intent, "comment", "implement").unwrap();
    assert_eq!(
        host.note(&intent, "comment", "implement"),
        Ok(before.clone())
    );
    assert_eq!(
        host.note(&intent, "comment", "verify"),
        Err(Error::Conflict)
    );
    let finding = Finding::Failed(Failure::Input);
    let report = host
        .link_result(&intent, finding.clone(), &product)
        .unwrap();
    let after = host.note(&report.link, "extra", "implement").unwrap();
    assert_eq!(
        host.link_result(&intent, finding.clone(), &product),
        Ok(report.clone())
    );
    assert_eq!(
        host.link_result(&intent, Finding::Failed(Failure::Execution), &product),
        Err(Error::Conflict)
    );
    let link = linked(&host, &report.link);
    assert_eq!(linked(&host, &before).source.position, 1);
    assert_eq!(link.source.position, 2);
    assert_eq!(linked(&host, &after).source.position, 3);
    assert_eq!(product.reader().read(&link.source).unwrap().attempt, intent);
    assert_eq!(
        product.reader().read(&linked(&host, &before).source),
        Err(Issue::Missing)
    );
    let mut forged = report.clone();
    forged.link = before;
    assert_eq!(host.report(&after, forged, &product), Err(Error::Mismatch));
    assert_eq!(
        host.report(&report.link, report.clone(), &product),
        Err(Error::Stale)
    );
    let settled = host.report(&after, report.clone(), &product).unwrap();
    assert_eq!(
        host.report(&after, report.clone(), &product),
        Ok(settled.clone())
    );
    assert_eq!(
        host.inspect(&settled, &product),
        Ok(Progress::Observed(settled.clone(), finding))
    );
    assert_eq!(host.history(head.work()).unwrap().len(), 6);
    assert_eq!(product.reader().records.borrow().len(), 1);
}

#[test]
fn equal_local_sequences_in_two_works_share_neither_operations_nor_source_positions() {
    let (mut host, first, p1) = admitted().unwrap();
    let (second, p2) = add_work(&mut host, first.work().scope.clone(), 2).unwrap();
    let a = host.attempt(&first, writing("alpha"), &p1).unwrap();
    let b = host.attempt(&second, writing("beta"), &p2).unwrap();
    assert_eq!(a.sequence(), b.sequence());
    host.claim(&a).unwrap();
    host.claim(&b).unwrap();
    let failure = Finding::Failed(Failure::Input);
    assert_eq!(
        host.link_result(&a, failure.clone(), &p2),
        Err(Error::Foreign)
    );
    let rb = host.link_result(&b, failure.clone(), &p2).unwrap();
    let ra = host.link_result(&a, failure.clone(), &p1).unwrap();
    assert_eq!(ra.link.sequence(), rb.link.sequence());
    let la = linked(&host, &ra.link);
    let lb = linked(&host, &rb.link);
    assert_eq!(la.source.origin, lb.source.origin);
    assert_eq!((lb.source.position, la.source.position), (1, 2));
    let ids = std::collections::BTreeSet::from([
        &la.operation,
        &lb.operation,
        &ra.operation,
        &rb.operation,
    ]);
    assert_eq!(ids.len(), 4);
    assert!(ids.iter().all(|s| s.len() <= 128));
    let ea = host.report(&ra.link, ra.clone(), &p1).unwrap();
    let eb = host.report(&rb.link, rb.clone(), &p2).unwrap();
    assert_eq!(ea.sequence(), eb.sequence());
    for (p, intent, report, link, end) in [(&p1, a, ra, la, ea), (&p2, b, rb, lb, eb)] {
        assert_eq!(host.find(&link.operation), Some(report.link.clone()));
        assert_eq!(host.find(&report.operation), Some(end.clone()));
        assert_eq!(
            host.link_result(&intent, failure.clone(), p),
            Ok(report.clone())
        );
        assert_eq!(
            host.report(&report.link, report.clone(), p),
            Ok(end.clone())
        );
        assert_eq!(
            host.inspect(&end, p),
            Ok(Progress::Observed(end.clone(), failure.clone()))
        );
        assert_eq!(host.history(end.work()).unwrap().len(), 4);
        assert_eq!(p.reader().records.borrow().len(), 1);
    }
}

#[test]
fn ordinary_sources_and_attempts_cannot_claim_reserved_command_names() {
    let (mut host, head, p) = admitted().unwrap();
    for name in ["result.1.link", "result.1.report"] {
        assert_eq!(host.attempt(&head, writing(name), &p), Err(Error::Conflict));
        assert_eq!(host.note(&head, name, "implement"), Err(Error::Conflict));
        assert_eq!(host.find(name), None);
    }
    let intent = host.attempt(&head, writing("allowed"), &p).unwrap();
    host.claim(&intent).unwrap();
    let r = host
        .link_result(&intent, Finding::Failed(Failure::Input), &p)
        .unwrap();
    assert_eq!(
        host.note(&r.link, &r.operation, "implement"),
        Err(Error::Conflict)
    );
    assert_eq!(host.find(&r.operation), None);
    host.report(&r.link, r.clone(), &p).unwrap();
}
