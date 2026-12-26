use super::*;
use instances::Error;
use std::sync::Weak;

const RAW:&[u8]=br#"{"resource_version":1,"id":"room","resources":[{"kind":"skill","description":"internal","name":"check","text":"private"}]}"#;

fn pending(c: &Catalog, p: Package) -> (Plan, Vec<Grant>) {
    let plan = c.prepare(vec![p]).unwrap();
    let info = &plan.selected()[0];
    let grant = plan
        .grant(&info.source, &info.revision, &[Kind::Skill])
        .unwrap();
    (plan, vec![grant])
}

#[test]
fn query_rejects_wrong_length_and_equal_length_substitution_without_leaking_text() {
    for substitute in ["sensitive", "changed"] {
        let mut c = Catalog::new().unwrap();
        let mut p = Package::builtin("home", RAW).unwrap();
        // 冻结检查后模拟 Reader 收到损坏正文，不修改原件、摘要或长度。
        Arc::get_mut(&mut p.bodies).unwrap()[0].text = substitute.into();
        let (plan, grants) = pending(&c, p);
        c.replace(plan, grants, |_, _| Ok(())).unwrap();
        let t = c.bind(Kind::Skill, "check").unwrap();
        let error = c.load(&t, Action::Preview, |_| Ok(())).err().unwrap();
        assert_eq!(error, Error::Execution(Fault::Failed));
        for private in ["private", "internal", "home", substitute] {
            assert!(!format!("{error:?} {error}").contains(private));
        }
    }
}

fn observed(c: &Catalog) -> (Plan, Vec<Grant>, Weak<[Body]>, Weak<super::super::Snapshot>) {
    let p = Package::builtin("home", RAW).unwrap();
    let bodies = Arc::downgrade(&p.bodies);
    let snapshot = Arc::downgrade(&p.candidate.data);
    let (plan, grants) = pending(c, p);
    (plan, grants, bodies, snapshot)
}

#[test]
fn staged_and_live_bodies_have_distinct_owners_and_rollback_preserves_only_live() {
    let mut c = Catalog::new().unwrap();
    let (plan, unused, abandoned, raw) = observed(&c);
    drop(plan);
    assert!(abandoned.upgrade().is_none() && raw.upgrade().is_none());
    drop(unused);
    let (plan, grants, live, current) = observed(&c);
    c.replace(plan, grants, |_, _| Ok(())).unwrap();
    let original = c.generation().to_owned();
    let ticket = c.bind(Kind::Skill, "check").unwrap();
    let (plan, grants, staged, raw) = observed(&c);
    assert_eq!(
        c.replace(plan, grants, |phase, _| {
            assert_eq!(live.strong_count(), 1);
            assert_eq!(staged.strong_count(), 1);
            assert!(raw.upgrade().is_some() && current.upgrade().is_some());
            if phase == Phase::Commit {
                Err(Reject::Cancelled)
            } else {
                Ok(())
            }
        }),
        Err(Error::Assembly(assembly::Error::Rejected(
            Reject::Cancelled
        )))
    );
    assert!(staged.upgrade().is_none() && raw.upgrade().is_none());
    assert_eq!(original, c.generation());
    assert_eq!(
        c.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
        "private"
    );
    let (plan, grants, next, raw) = observed(&c);
    c.replace(plan, grants, |_, _| Ok(())).unwrap();
    assert_ne!(original, c.generation());
    assert!(live.upgrade().is_none() && current.upgrade().is_none());
    assert_eq!(
        c.load(&ticket, Action::Preview, |_| panic!()).err(),
        Some(Error::Stale)
    );
    c.revoke();
    assert!(next.upgrade().is_none() && raw.upgrade().is_none());
    let (plan, grants, final_group, raw) = observed(&c);
    c.replace(plan, grants, |_, _| Ok(())).unwrap();
    drop(c);
    assert!(final_group.upgrade().is_none() && raw.upgrade().is_none());
}
