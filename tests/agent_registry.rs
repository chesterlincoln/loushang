use loushang::harness::registry::{Error::*, Registry};

#[test]
fn quotas_include_root_and_pending_slots() {
    assert!(matches!(Registry::new(0, 1), Err(Capacity)));
    let tree = Registry::new(2, 2).unwrap();
    let root = tree.root();
    let slot = tree.reserve(&root, "check").unwrap();
    assert_eq!(tree.resolve(&root, "check"), Err(Missing));
    assert_eq!(tree.resolve(&root, "/root/check"), Err(Missing));
    assert!(tree.descendants(&root).unwrap().is_empty());
    assert!(matches!(tree.reserve(&root, "check"), Err(Conflict)));
    assert!(matches!(tree.reserve(&root, "other"), Err(Capacity)));
    drop(slot);
    let registration = tree.reserve(&root, "check").unwrap().commit();
    let id = registration.agent();
    drop(registration);
    assert_eq!(tree.resolve(&root, "check"), Ok(id));
    assert!(matches!(tree.reserve(&root, "other"), Err(Capacity)));
}

#[test]
fn names_and_depth_are_checked_before_spending_a_slot() {
    let tree = Registry::new(2, 1).unwrap();
    let root = tree.root();
    for name in [
        "", "A", "/root", "a/b", ".", "..", "tab\t", "工作", "a b", "x\n",
    ] {
        assert!(matches!(tree.reserve(&root, name), Err(InvalidName)));
        assert_eq!(
            tree.resolve(&root, name),
            if name == "/root" {
                Ok(root.clone())
            } else {
                Err(InvalidName)
            }
        );
    }
    let child = tree.reserve(&root, "review_0-a").unwrap().commit();
    assert!(matches!(tree.reserve(&child.agent(), "next"), Err(Depth)));
    let single = Registry::new(3, 0).unwrap();
    assert!(matches!(single.reserve(&single.root(), "x"), Err(Depth)));
}

#[test]
fn scope_precedence_and_ambiguity() {
    let tree = Registry::new(6, 2).unwrap();
    let root = tree.root();
    let right = tree.reserve(&root, "a1").unwrap().commit();
    let left = tree.reserve(&root, "a").unwrap().commit();
    let first = tree.reserve(&left.agent(), "qa").unwrap().commit();
    assert_eq!(tree.resolve(&root, "qa"), Ok(first.agent()));
    assert_eq!(tree.resolve(&right.agent(), "qa"), Err(Missing));
    assert_eq!(
        tree.resolve(&right.agent(), "/root/a/qa"),
        Ok(first.agent())
    );
    let second = tree.reserve(&right.agent(), "qa").unwrap().commit();
    assert_eq!(tree.resolve(&root, "qa"), Err(Ambiguous));
    let mut direct = tree.reserve(&root, "qa").unwrap().commit();
    assert_eq!(tree.resolve(&root, "qa"), Ok(direct.agent()));
    assert_eq!(
        tree.descendants(&root),
        Ok(vec![
            left.agent(),
            first.agent(),
            right.agent(),
            second.agent(),
            direct.agent()
        ])
    );
    assert_eq!(tree.descendants(&left.agent()), Ok(vec![first.agent()]));
    assert_eq!(direct.confirm_closed(), Ok(true));
    assert_eq!(tree.resolve(&root, "qa"), Err(Ambiguous));
}

#[test]
fn stale_owners_cannot_touch_new_occupants() {
    let tree = Registry::new(3, 2).unwrap();
    let root = tree.root();
    let mut parent = tree.reserve(&root, "review").unwrap().commit();
    let old = parent.agent();
    let pending = tree.reserve(&old, "child").unwrap();
    assert_eq!(parent.confirm_closed(), Err(ChildrenRemain));
    let mut child = pending.commit();
    assert_eq!(parent.confirm_closed(), Err(ChildrenRemain));
    assert_eq!(child.confirm_closed(), Ok(true));
    assert_eq!(parent.confirm_closed(), Ok(true));
    let new = tree.reserve(&root, "review").unwrap().commit();
    assert_eq!(old.path(), new.agent().path());
    assert_ne!(old, new.agent());
    assert_eq!(parent.confirm_closed(), Ok(false));
    assert_eq!(tree.resolve(&root, "review"), Ok(new.agent()));
    let other = Registry::new(3, 2).unwrap();
    for wrong in [old, other.root()] {
        assert_eq!(tree.resolve(&wrong, "/root"), Err(Stale));
        assert_eq!(tree.descendants(&wrong), Err(Stale));
        assert!(matches!(tree.reserve(&wrong, "x"), Err(Stale)));
    }
}

#[test]
fn two_reservations_are_independent() {
    let tree = Registry::new(3, 2).unwrap();
    let root = tree.root();
    let a = tree.reserve(&root, "a").unwrap();
    let b = tree.reserve(&root, "b").unwrap();
    drop(a);
    let next = tree.reserve(&root, "a").unwrap();
    assert_eq!(tree.resolve(&root, "b"), Err(Missing));
    assert!(matches!(tree.reserve(&root, "b"), Err(Conflict)));
    let live = b.commit();
    for bad in ["/root//b", "/root/b/", "/root/B"] {
        assert_eq!(tree.resolve(&root, bad), Err(Missing));
    }
    let before = tree.descendants(&root).unwrap();
    let second = next.commit();
    assert_eq!(before, vec![live.agent()]);
    assert_eq!(
        tree.descendants(&root).unwrap(),
        vec![second.agent(), live.agent()]
    );
}

#[test]
fn concurrent_reservations_cannot_spend_the_last_slot_twice() {
    for (name, expected) in [("a", Conflict), ("b", Capacity)] {
        let tree = Registry::new(2, 2).unwrap();
        let root = tree.root();
        let ready = std::sync::Barrier::new(2);
        let reserve = |n: &str| {
            ready.wait();
            tree.reserve(&root, n)
        };
        std::thread::scope(|scope| {
            let a = scope.spawn(|| reserve("a"));
            let b = reserve(name);
            let slot = match (a.join().unwrap(), b) {
                (Ok(slot), Err(e)) | (Err(e), Ok(slot)) if e == expected => slot,
                _ => panic!("expected one winner"),
            };
            assert!(tree.descendants(&root).unwrap().is_empty());
            let owner = slot.commit();
            assert_eq!(tree.descendants(&root).unwrap(), vec![owner.agent()]);
        });
    }
}

#[test]
fn parent_close_and_reservation_have_a_single_order() {
    let tree = Registry::new(3, 2).unwrap();
    let mut owner = tree.reserve(&tree.root(), "worker").unwrap().commit();
    let parent = owner.agent();
    let ready = std::sync::Barrier::new(2);
    let (close, reserve) = std::thread::scope(|scope| {
        let join = scope.spawn(|| {
            ready.wait();
            owner.confirm_closed()
        });
        ready.wait();
        let reservation = tree.reserve(&parent, "child");
        (join.join().unwrap(), reservation)
    });
    match (close, reserve) {
        (Ok(true), Err(Stale)) => {}
        (Err(ChildrenRemain), Ok(slot)) => {
            drop(slot);
            assert_eq!(owner.confirm_closed(), Ok(true));
        }
        _ => panic!("orphan or spurious refusal"),
    }
    assert!(tree.descendants(&tree.root()).unwrap().is_empty());
}
