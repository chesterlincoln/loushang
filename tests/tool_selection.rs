use loushang::harness::tools::{Change::*, Error, Registration, Selection};

fn row(name: &str, allowed: bool) -> Registration {
    Registration {
        name: name.into(),
        source: "local".into(),
        allowed,
    }
}

#[test]
fn policy_filters_intent_without_erasing_it() {
    let mut s = Selection::new(&["read", "write"]).unwrap();
    let initial = s.view();
    assert!(initial.active().is_empty());
    let v = s
        .publish(
            &initial,
            &[row("write", false), row("read", true), row("list", true)],
        )
        .unwrap();
    assert_eq!(v.registered().len(), 3);
    assert_eq!(v.allowed(), ["read", "list"]);
    assert_eq!(v.active(), ["read"]);
    let v = s
        .edit(&v, Only(&["write", "later", "list", "write"]))
        .unwrap();
    assert_eq!(v.requested(), ["write", "later", "list"]);
    assert_eq!(v.active(), ["list"]);
    let v = s
        .publish(
            &v,
            &[
                row("later", true),
                row("list", true),
                row("write", true),
                row("read", true),
            ],
        )
        .unwrap();
    assert_eq!(v.active(), ["write", "later", "list"]);
    let v = s.edit(&v, Only(&[])).unwrap();
    assert!(v.only() && v.active().is_empty());
    let v = s.edit(&v, Enable("list")).unwrap();
    assert_eq!(v.active(), ["list"]);
    let v = s
        .publish(&v, &[row("read", true), row("write", false)])
        .unwrap();
    assert!(v.active().is_empty());
    let v = s.edit(&v, ResetAll).unwrap();
    assert_eq!(v.active(), ["read"]);
    assert_eq!(v.requested(), ["read", "write"]);
    assert!(!v.only());
}

#[test]
fn suppression_outlives_withdrawal_and_replacement() {
    let mut s = Selection::new(&["read", "list"]).unwrap();
    let v = s.edit(&s.view(), Disable("read")).unwrap();
    let v = s.publish(&v, &[row("read", true)]).unwrap();
    assert!(v.active().is_empty());
    let v = s.publish(&v, &[]).unwrap();
    let mut read = row("read", true);
    read.source = "replacement".into();
    let v = s.publish(&v, &[row("list", true), read]).unwrap();
    assert_eq!(v.active(), ["list"]);
    assert_eq!(v.disabled(), ["read"]);
    let v = s.edit(&v, Reset("read")).unwrap();
    assert_eq!(v.active(), ["read", "list"]);
    let v = s.edit(&v, Disable("read")).unwrap();
    let same = s.edit(&v, Disable("read")).unwrap();
    assert_eq!(
        s.edit(&v, Enable("read")).unwrap().active(),
        ["read", "list"]
    );
    assert_eq!(same.active(), ["list"]);
}

#[test]
fn bad_batch_changes_nothing() {
    let mut s = Selection::new(&[]).unwrap();
    let v = s.view();
    for name in ["", "x y", "读", &"x".repeat(65)] {
        assert_eq!(s.edit(&v, Only(&["ok", name])).err(), Some(Error::Invalid));
    }
    assert_eq!(
        s.publish(&v, &[row("same", true), row("same", false)])
            .err(),
        Some(Error::Duplicate)
    );
    assert_eq!(s.edit(&v, Only(&["x"; 129])).err(), Some(Error::Limit));
    let names: Vec<_> = (0..128).map(|i| i.to_string()).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let full = s.edit(&v, Only(&names)).unwrap();
    assert_eq!(s.edit(&full, Disable("overflow")).err(), Some(Error::Limit));
    assert_eq!(s.view().requested(), names);
}

#[test]
fn competing_snapshots_have_one_winner_and_no_cross_session_edits() {
    let a = std::sync::Mutex::new(Selection::new(&[]).unwrap());
    let stale = a.lock().unwrap().view();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let barrier = &barrier;
        let a = &a;
        let stale = &stale;
        let handles = ["x", "y"].map(|name| {
            scope.spawn(move || {
                barrier.wait();
                a.lock().unwrap().edit(stale, Only(&[name])).err()
            })
        });
        let results = handles.map(|h| h.join().unwrap());
        assert!(matches!(
            results,
            [None, Some(Error::Stale)] | [Some(Error::Stale), None]
        ));
    });
    let mut b = Selection::new(&[]).unwrap();
    assert_eq!(b.publish(&stale, &[]).err(), Some(Error::Stale));
    assert!(b.view().requested().is_empty());
    assert!(stale.requested().is_empty());
}

#[test]
fn publication_invalidates_even_an_identical_table() {
    let mut session = Selection::new(&["read"]).unwrap();
    let initial = session.view();
    let rows = [row("read", true)];
    let first = session.publish(&initial, &rows).unwrap();
    let second = session.publish(&first.clone(), &rows).unwrap();
    assert_eq!(initial.revision(), 0);
    assert_eq!(first.revision(), 1);
    assert_eq!(second.revision(), 2);
    assert_eq!(first.active(), second.active());
    assert_eq!(session.edit(&first, ResetAll).err(), Some(Error::Stale));
    assert_eq!(session.publish(&first, &[]).err(), Some(Error::Stale));
}

#[test]
fn changed_intent_invalidates_even_when_active_names_do_not_change() {
    let mut session = Selection::new(&["read", "read"]).unwrap();
    let default = session
        .publish(&session.view(), &[row("read", true)])
        .unwrap();
    assert_eq!(default.defaults(), ["read"]);
    let explicit = session.edit(&default, Enable("read")).unwrap();
    assert_eq!(default.active(), explicit.active());
    assert_eq!(explicit.enabled(), ["read"]);
    assert_eq!(explicit.revision(), default.revision() + 1);
    assert_eq!(
        session.edit(&default, Disable("read")).err(),
        Some(Error::Stale)
    );
    let same = session.edit(&explicit, Enable("read")).unwrap();
    assert_eq!(same.revision(), explicit.revision());
    let only = session.edit(&explicit, Only(&["read"])).unwrap();
    assert_eq!(only.active(), explicit.active());
    assert_eq!(only.revision(), explicit.revision() + 1);
    assert_eq!(session.edit(&same, ResetAll).err(), Some(Error::Stale));
    let cleared = session.edit(&only, Reset("read")).unwrap();
    assert!(cleared.only() && cleared.active().is_empty());
}

#[test]
fn invalid_source_preserves_the_previous_table_for_retry() {
    let mut session = Selection::new(&["read"]).unwrap();
    let current = session
        .publish(&session.view(), &[row("read", true)])
        .unwrap();
    let mut denied = row("read", false);
    denied.source = "wrong source".into();
    assert_eq!(
        session
            .publish(&current, &[row("list", true), denied])
            .err(),
        Some(Error::Invalid)
    );
    assert_eq!(session.view().registered().len(), 1);
    assert_eq!(session.view().active(), ["read"]);
    let next = session.publish(&current, &[row("read", false)]).unwrap();
    assert_eq!(next.revision(), current.revision() + 1);
    assert!(next.active().is_empty());
    drop(session);
    assert_eq!(current.active(), ["read"]);
    assert_eq!(current.registered()[0].source, "local");
}

#[test]
fn exact_bounds_and_order_are_shared_across_configurations() {
    let mut session = Selection::new(&["Read", "read"]).unwrap();
    let name = "a_-0".repeat(16);
    let v = session.edit(&session.view(), Disable(&name)).unwrap();
    let v = session
        .edit(&v, Only(&["read", &name, "Read", &name]))
        .unwrap();
    assert!(v.disabled().is_empty());
    let mut rows: Vec<_> = (0..125).map(|n| row(&n.to_string(), true)).collect();
    rows.extend([row("Read", true), row("read", true), row(&name, true)]);
    let v = session.publish(&v, &rows).unwrap();
    assert_eq!(v.registered().len(), 128);
    assert_eq!(v.active(), ["read", name.as_str(), "Read"]);
    rows.push(row("extra", true));
    assert_eq!(session.publish(&v, &rows).err(), Some(Error::Limit));
    let v = session.edit(&v, ResetAll).unwrap();
    assert_eq!(v.active(), ["Read", "read"]);
    assert_eq!(Selection::new(&["same"; 129]).err(), Some(Error::Limit));
}

#[test]
fn diagnostics_explain_recovery_without_echoing_private_names() {
    let private = "private item";
    let error = Selection::new(&[private]).err().unwrap();
    assert_eq!(error, Error::Invalid);
    assert!(!error.to_string().contains(private));
    assert!(error.to_string().contains("工具名"));
    assert!(Error::Duplicate.to_string().contains("重复"));
    assert!(Error::Limit.to_string().contains("容量"));
    assert!(Error::Stale.to_string().contains("重新读取"));
}
