use super::*;
#[test]
fn concurrent_first_read_returns_one_id_per_book() {
    let create = || {
        Ledger::new(Scope {
            workspace: "shared".into(),
            product: "count".into(),
        })
        .unwrap()
    };
    let book = create();
    std::thread::scope(|s| {
        let callers: Vec<_> = (0..8).map(|_| s.spawn(|| book.archive_id())).collect();
        for t in callers {
            assert_eq!(t.join().unwrap(), book.archive_id());
        }
    });
    assert_ne!(book.archive_id(), create().archive_id());
}

#[test]
fn no_history_can_escape_via_an_empty_replay_ledger() {
    let book = Ledger::new(Scope {
        workspace: "shared".into(),
        product: "count".into(),
    })
    .unwrap();
    assert_eq!(book.into_replayed(), None);
}
