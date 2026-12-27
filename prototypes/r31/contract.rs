use tools::{Change::*, Error, Registration, Selection};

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
