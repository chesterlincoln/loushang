use loushang::harnesswork::{self as work, goal::*};

fn scope() -> work::Scope {
    work::Scope {
        product: "notes".into(),
        workspace: "repo".into(),
    }
}
fn request() -> Request {
    Request {
        text: "整理交付报告".into(),
        requirements: ["scope", "risks", "changes"]
            .map(|id| Requirement {
                id: id.into(),
                text: format!("列明 {id}"),
                acceptance: "提供出处".into(),
            })
            .into(),
    }
}
fn fresh() -> Goal {
    Goal::new(scope(), "daily", request()).unwrap()
}
fn route(g: &Goal) -> Route {
    Route {
        basis: g.current().version.clone(),
        method: "notes".into(),
        method_revision: 2,
        source: "spec-2".into(),
        context: "session-4".into(),
        limit: 2,
        tasks: ["outline", "review"]
            .map(|id| Task {
                step: work::Step {
                    id: id.into(),
                    role: id.into(),
                },
                action: format!("处理 {id}"),
                evidence: "带版本的资料".into(),
            })
            .into(),
        origins: vec![work::Origin {
            store: "local".into(),
            session: "work".into(),
            branch: "root".into(),
        }],
    }
}
fn prepare(r: &Route) -> Change {
    Change::Prepare {
        route: r.clone(),
        reason: "按优先顺序开始".into(),
    }
}
fn adjust(r: &Route, list: &[&str]) -> Change {
    Change::Adjust {
        current: r.clone(),
        selected: list.iter().map(|s| s.to_string()).collect(),
        reason: "优先核对风险".into(),
    }
}
fn confirm(r: &Route) -> Change {
    Change::Confirm {
        current: r.clone(),
        reviewer: "manager".into(),
    }
}
fn revise(r: Request) -> Change {
    Change::Revise {
        request: r,
        reason: "补充用户反馈".into(),
    }
}
fn assignment(r: &Route) -> Assignment {
    Assignment {
        current: r.clone(),
        work: work::WorkId {
            scope: scope(),
            id: "run-73".into(),
        },
        operation: "submit-81".into(),
        batch: "batch-5".into(),
        binding: "snapshot-12".into(),
    }
}
fn prepared() -> (Goal, Route, Version) {
    let mut g = fresh();
    let r = route(&g);
    let v = g.edit("propose", &r.basis, prepare(&r)).unwrap();
    (g, r, v)
}

#[test]
fn priority_adjustment_keeps_all_unplanned_items_and_history() {
    let (mut g, r, v) = prepared();
    assert_eq!(g.scope(), &scope());
    assert_eq!(g.target(), "daily");
    let initial = g.current().candidate.clone().unwrap();
    assert_eq!(initial.selected, ["scope", "risks"]);
    assert_eq!(initial.remaining, ["changes"]);
    let after = g
        .edit("select", &v, adjust(&r, &["changes", "risks"]))
        .unwrap();
    let c = g.current().candidate.as_ref().unwrap();
    assert_eq!(c.selected, ["changes", "risks"]);
    assert_eq!(c.remaining, ["scope"]);
    assert_eq!(c.route, r);
    assert_eq!(c.number, after.sequence());
    assert_eq!(c.revision, 1);
    assert_eq!(
        g.find("propose").unwrap().candidate.as_ref().unwrap(),
        &initial
    );
    assert_eq!(g.edit("late", &v, confirm(&r)), Err(Error::Stale));
    assert_eq!(g.history().len(), 3);
}

#[test]
fn rejected_changes_do_not_occupy_command_or_change_snapshot() {
    let (mut g, r, v) = prepared();
    let before = g.current().clone();
    for bad in [
        &[][..],
        &["unknown"],
        &["scope", "scope"],
        &["scope", "risks", "changes"],
    ] {
        assert_eq!(g.edit("edit", &v, adjust(&r, bad)), Err(Error::Selection));
    }
    assert_eq!(
        g.edit("edit", &v, adjust(&r, &["scope", "risks"])),
        Err(Error::Invalid)
    );
    assert_eq!(g.edit("edit", &v, revise(request())), Err(Error::Invalid));
    assert_eq!(g.current(), &before);
    assert!(g.find("edit").is_none());
    assert!(g.edit("edit", &v, adjust(&r, &["risks"])).is_ok());
}

#[test]
fn exact_command_retries_recover_old_record_without_reapplying() {
    let (mut g, r, v) = prepared();
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    assert_eq!(g.edit("propose", &r.basis, prepare(&r)), Ok(v.clone()));
    assert_eq!(
        g.edit("confirm", &v, adjust(&r, &["risks"])),
        Err(Error::Conflict)
    );
    assert_eq!(
        g.edit("confirm", &approved, confirm(&r)),
        Err(Error::Conflict)
    );
    assert_eq!(&g.current().version, &approved);
    assert_eq!(g.current().reviewer.as_deref(), Some("manager"));
    assert_eq!(g.history().len(), 3);
}

#[test]
fn revision_invalidates_review_but_preserves_reason_and_original() {
    let (mut g, r, v) = prepared();
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    let mut updated = request();
    updated.requirements.remove(0);
    updated.requirements[0].acceptance = "核对来源和版本".into();
    let change = revise(updated.clone());
    let newer = g.edit("correct", &approved, change.clone()).unwrap();
    assert_eq!(g.current().revision, 2);
    assert_eq!(g.current().change.as_deref(), Some(&change));
    assert_eq!(g.current().request.as_ref(), &updated);
    assert_eq!(g.history()[0].request.as_ref(), &request());
    assert!(g.current().candidate.is_none() && g.current().reviewer.is_none());
    assert_eq!(
        g.edit("reuse", &newer, revise(request())),
        Err(Error::Invalid)
    );
    assert_eq!(g.edit("late", &newer, prepare(&r)), Err(Error::Stale));
    let mut ledger = work::Ledger::new(scope()).unwrap();
    assert_eq!(
        g.assign("ship", &approved, assignment(&r), &mut ledger),
        Err(Error::Stale)
    );
    assert_eq!(
        g.assign("ship", &newer, assignment(&r), &mut ledger),
        Err(Error::Phase)
    );
    assert_eq!(ledger.find("submit-81"), None);
    let fresh_route = route(&g);
    g.edit("again", &newer, prepare(&fresh_route)).unwrap();
    assert_eq!(
        g.current().candidate.as_ref().unwrap().selected,
        ["risks", "changes"]
    );
}

#[test]
fn cross_instance_and_late_product_results_fail() {
    let (mut g, r, v) = prepared();
    let (_, other, other_v) = prepared();
    assert_ne!(v, other_v);
    assert_eq!(
        g.edit("foreign", &other_v, confirm(&r)),
        Err(Error::Foreign)
    );
    assert_eq!(g.edit("foreign", &v, prepare(&other)), Err(Error::Foreign));
    assert_eq!(g.edit("foreign", &v, confirm(&other)), Err(Error::Changed));
    assert_eq!(g.edit("old", &v, prepare(&r)), Err(Error::Stale));
}

#[test]
fn any_product_drift_blocks_edits_confirmation_and_handoff() {
    let (mut g, r, v) = prepared();
    let mut ledger = work::Ledger::new(scope()).unwrap();
    let mutations: [fn(&mut Route); 7] = [
        |x| x.method = "alternate".into(),
        |x| x.method_revision += 1,
        |x| x.source = "new".into(),
        |x| x.context = "other".into(),
        |x| x.limit = 3,
        |x| x.tasks.swap(0, 1),
        |x| x.origins[0].branch = "new".into(),
    ];
    for change in mutations {
        let mut changed = r.clone();
        change(&mut changed);
        assert_eq!(
            g.edit("edit", &v, adjust(&changed, &["risks"])),
            Err(Error::Changed)
        );
        assert_eq!(
            g.edit("confirm", &v, confirm(&changed)),
            Err(Error::Changed)
        );
    }
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    for change in mutations {
        let mut changed = r.clone();
        change(&mut changed);
        assert_eq!(
            g.assign("go", &approved, assignment(&changed), &mut ledger),
            Err(Error::Changed)
        );
    }
    assert_eq!(ledger.find("submit-81"), None);
    assert_eq!(g.current().version, approved);
}

#[test]
fn changing_selection_or_repreparing_demands_new_review() {
    let (mut g, r, v) = prepared();
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    let update = g.edit("change", &approved, adjust(&r, &["risks"])).unwrap();
    let mut ledger = work::Ledger::new(scope()).unwrap();
    assert!(g.current().reviewer.is_none());
    assert_eq!(
        g.assign("go", &update, assignment(&r), &mut ledger),
        Err(Error::Phase)
    );
    let second = g.edit("review", &update, confirm(&r)).unwrap();
    for change in [0, 1, 2] {
        let mut changed = route(&g);
        match change {
            0 => changed.method_revision = 1,
            1 => changed.source = "replaced".into(),
            _ => changed.tasks[0].step.role = "admin".into(),
        }
        assert_eq!(
            g.edit("replace", &second, prepare(&changed)),
            Err(Error::Changed)
        );
    }
    let mut changed = route(&g);
    changed.method_revision = 3;
    changed.source = "spec-3".into();
    g.edit("replace", &second, prepare(&changed)).unwrap();
    assert!(g.current().reviewer.is_none());
    assert_eq!(g.current().revision, 1);
    assert_eq!(
        g.current()
            .candidate
            .as_ref()
            .unwrap()
            .route
            .method_revision,
        3
    );
}

#[test]
fn one_admission_with_fixed_goal_method_batch_and_operation() {
    let (mut g, r, v) = prepared();
    let mut ledger = work::Ledger::new(scope()).unwrap();
    let a = assignment(&r);
    assert_eq!(
        g.assign("go", &v, a.clone(), &mut ledger),
        Err(Error::Phase)
    );
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    let mut foreign = a.clone();
    foreign.work.scope.workspace = "copy".into();
    assert_eq!(
        g.assign("go", &approved, foreign, &mut ledger),
        Err(Error::Foreign)
    );
    let result = g.assign("go", &approved, a.clone(), &mut ledger).unwrap();
    assert_eq!(
        g.assign("go", &approved, a.clone(), &mut ledger),
        Ok(result.clone())
    );
    let Disposition::Admitted(receipt) = result else {
        panic!()
    };
    assert_eq!(receipt.sequence(), 0);
    assert_eq!(receipt.work(), &a.work);
    let history = ledger.history(&a.work).unwrap();
    let view = work::View::replay(&receipt, history).unwrap();
    let spec = view.admission();
    assert_eq!(spec.target, "daily");
    assert_eq!(spec.revision, 1);
    assert_eq!(spec.method_revision, 2);
    assert_eq!(spec.operation, "submit-81");
    assert_eq!(spec.batch, "batch-5");
    assert_eq!(spec.binding, "snapshot-12");
    assert_eq!(spec.steps[1].role, "review");
    assert_eq!(spec.origins, r.origins);
    assert_eq!(history.len(), 1);
    assert_eq!(g.edit("go", &approved, confirm(&r)), Err(Error::Conflict));
    let mut changed = a.clone();
    changed.batch = "other".into();
    assert_eq!(
        g.assign("go", &approved, changed, &mut ledger),
        Err(Error::Conflict)
    );
    let mut other = work::Ledger::new(scope()).unwrap();
    assert_eq!(
        g.assign("go", &approved, a.clone(), &mut other),
        Err(Error::Unverified)
    );
    assert!(other.find("submit-81").is_none());
    let end = g.current().version.clone();
    assert_eq!(g.assign("second", &end, a, &mut ledger), Err(Error::Phase));
}

#[test]
fn refusal_burns_candidate_and_names_but_is_not_admission() {
    let (mut g, r, v) = prepared();
    let mut ledger = work::Ledger::new(scope()).unwrap();
    let a = assignment(&r);
    ledger
        .accept(work::Admission {
            work: a.work.clone(),
            target: "different".into(),
            revision: 1,
            method: "other".into(),
            method_revision: 1,
            batch: "occupied".into(),
            binding: "old".into(),
            operation: "prior".into(),
            steps: vec![r.tasks[0].step.clone()],
            origins: r.origins.clone(),
        })
        .unwrap();
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    let mut conflict = a.clone();
    conflict.operation = "prior".into();
    assert_eq!(
        g.assign("go", &approved, conflict, &mut ledger),
        Err(Error::Conflict)
    );
    let refused = Disposition::Refused(work::Error::Conflict);
    for _ in 0..2 {
        assert_eq!(
            g.assign("go", &approved, a.clone(), &mut ledger),
            Ok(refused.clone())
        );
    }
    assert!(ledger.find(&a.operation).is_none());
    assert_eq!(g.current().outcome, Some(refused));
    let cut = g.current().version.clone();
    assert_eq!(g.edit("again", &cut, confirm(&r)), Err(Error::Phase));
    let new = route(&g);
    let v = g.edit("new", &cut, prepare(&new)).unwrap();
    let v = g.edit("approve", &v, confirm(&new)).unwrap();
    let mut second = assignment(&new);
    second.work.id = "free".into();
    second.operation = "free-op".into();
    second.batch = "free-batch".into();
    assert_eq!(
        g.assign("allocate", &v, second.clone(), &mut ledger),
        Err(Error::Conflict)
    );
    second.binding = "free-binding".into();
    for field in 0..4 {
        let mut reuse = second.clone();
        match field {
            0 => reuse.work = a.work.clone(),
            1 => reuse.operation = a.operation.clone(),
            2 => reuse.batch = a.batch.clone(),
            _ => reuse.binding = a.binding.clone(),
        }
        assert_eq!(
            g.assign("allocate", &v, reuse, &mut ledger),
            Err(Error::Conflict)
        );
        assert_eq!(g.current().version, v);
    }
    assert!(matches!(
        g.assign("allocate", &v, second, &mut ledger),
        Ok(Disposition::Admitted(_))
    ));
}

#[test]
fn malformed_requests_and_routes_rejected_before_publication() {
    for invalid in [0, 1, 2, 3] {
        let mut bad = request();
        match invalid {
            0 => bad.text = "x".repeat(8193),
            1 => bad.requirements.clear(),
            2 => bad.requirements.push(bad.requirements[0].clone()),
            _ => bad.requirements[1].acceptance = " ".into(),
        }
        assert!(matches!(Goal::new(scope(), "id", bad), Err(Error::Invalid)));
    }
    let mut g = fresh();
    let r = route(&g);
    for invalid in [0, 1, 2, 3, 4] {
        let mut bad = r.clone();
        match invalid {
            0 => bad.tasks.clear(),
            1 => bad.limit = 0,
            2 => bad.origins.push(bad.origins[0].clone()),
            3 => bad.tasks.push(bad.tasks[0].clone()),
            _ => bad.tasks[0].action = "\0".into(),
        }
        assert_eq!(g.edit("try", &r.basis, prepare(&bad)), Err(Error::Invalid));
    }
    assert_eq!(g.history().len(), 1);
}

#[test]
fn work_takes_revised_request_and_replaced_method_not_sequence_or_original() {
    let (mut g, _, proposed) = prepared();
    let mut replacement = request();
    replacement.requirements[0].acceptance = "附录按条目列明正式版本和页码".into();
    let rev = g
        .edit("new-request", &proposed, revise(replacement))
        .unwrap();
    let mut next = route(&g);
    next.method_revision = 9;
    next.source = "spec-9".into();
    next.context = "session-5".into();
    next.tasks[1].step.id = "citations".into();
    let proposed = g.edit("replace", &rev, prepare(&next)).unwrap();
    assert_eq!(g.current().candidate.as_ref().unwrap().revision, 2);
    assert_eq!(g.current().candidate.as_ref().unwrap().number, 3);
    let approved = g.edit("approve", &proposed, confirm(&next)).unwrap();
    assert_eq!(approved.sequence(), 4);
    let mut foreign = scope();
    foreign.product = "other".into();
    let mut wrong = work::Ledger::new(foreign).unwrap();
    assert_eq!(
        g.assign("ship", &approved, assignment(&next), &mut wrong),
        Err(Error::Foreign)
    );
    assert_eq!(g.current().version, approved);
    let mut ledger = work::Ledger::new(scope()).unwrap();
    let Disposition::Admitted(r) = g
        .assign("ship", &approved, assignment(&next), &mut ledger)
        .unwrap()
    else {
        panic!()
    };
    let view = work::View::replay(&r, ledger.history(r.work()).unwrap()).unwrap();
    assert_eq!(
        (view.admission().revision, view.admission().method_revision),
        (2, 9)
    );
    assert_eq!(view.admission().steps[1].id, "citations");
    assert_eq!(r.sequence(), 0);
}

#[test]
fn same_event_on_another_ledger_cannot_confirm_a_retry() {
    let (mut g, r, v) = prepared();
    let approved = g.edit("confirm", &v, confirm(&r)).unwrap();
    let a = assignment(&r);
    let mut original = work::Ledger::new(scope()).unwrap();
    let mut duplicate = work::Ledger::new(scope()).unwrap();
    let result = g
        .assign("handoff", &approved, a.clone(), &mut original)
        .unwrap();
    let Disposition::Admitted(receipt) = &result else {
        panic!()
    };
    let spec = work::View::replay(receipt, original.history(&a.work).unwrap())
        .unwrap()
        .admission()
        .clone();
    let copied = duplicate.accept(spec).unwrap();
    assert_eq!(copied.work(), receipt.work());
    assert_eq!(copied.sequence(), receipt.sequence());
    assert_ne!(&copied, receipt);
    assert_eq!(
        g.assign("handoff", &approved, a.clone(), &mut duplicate),
        Err(Error::Unverified)
    );
    assert_eq!(duplicate.history(&a.work).unwrap().len(), 1);
    assert_eq!(g.assign("handoff", &approved, a, &mut original), Ok(result));
}

#[test]
fn full_history_still_allows_a_precise_read_but_no_new_command() {
    let (mut g, r, v) = prepared();
    for n in 2..=128 {
        let fresh = route(&g);
        let receipt = g
            .edit(&format!("suggest-{n}"), &fresh.basis, prepare(&fresh))
            .unwrap();
        assert_eq!(receipt.sequence(), n);
    }
    let now = route(&g);
    assert_eq!(
        g.edit("extra", &now.basis, prepare(&now)),
        Err(Error::Capacity)
    );
    assert_eq!(g.find("propose").unwrap().version, v);
    assert_eq!(g.edit("propose", &r.basis, prepare(&r)), Ok(v));
    assert_eq!(g.history().len(), 129);
    assert_eq!(g.current().version, now.basis);
}

#[test]
fn changing_methods_and_revising_does_not_allow_downgrade_or_rebinding() {
    let (mut g, _, v) = prepared();
    let mut other = route(&g);
    other.method = "alternative".into();
    other.source = "alt-1".into();
    let next = g.edit("alternative", &v, prepare(&other)).unwrap();
    let mut update = request();
    update.text.push_str("，增加引用");
    let current = g.edit("update", &next, revise(update)).unwrap();
    let mut original = route(&g);
    original.method_revision = 1;
    assert_eq!(
        g.edit("return", &current, prepare(&original)),
        Err(Error::Changed)
    );
    original.method_revision = 2;
    original.source = "tampered".into();
    assert_eq!(
        g.edit("return", &current, prepare(&original)),
        Err(Error::Changed)
    );
    original.source = "spec-2".into();
    g.edit("return", &current, prepare(&original)).unwrap();
}

#[test]
fn concurrent_approvals_of_one_snapshot_publish_only_one_decision() {
    use std::sync::{Barrier, Mutex};
    use std::thread;
    let (g, r, v) = prepared();
    let shared = Mutex::new(g);
    let start = Barrier::new(2);
    let results = thread::scope(|s| {
        let approve = |user: &str| {
            let decision = Change::Confirm {
                current: r.clone(),
                reviewer: user.into(),
            };
            start.wait();
            shared.lock().unwrap().edit(user, &v, decision)
        };
        let a = s.spawn(move || approve("user-a"));
        let b = s.spawn(move || approve("user-b"));
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|x| x.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|x| **x == Err(Error::Stale)).count(),
        1
    );
    let g = shared.into_inner().unwrap();
    assert_eq!(g.history().len(), 3);
    assert_eq!(g.current().reviewer, g.current().command);
}
