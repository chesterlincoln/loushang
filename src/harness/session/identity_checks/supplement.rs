use super::*;
use std::{fs, os::unix::fs::PermissionsExt};

fn generated(ids: impl Iterator<Item = usize>, value: usize) -> Action {
    Assistant {
        text: String::new(),
        calls: ids.map(|id| format!("{id:064x}.{value:064x}")).collect(),
    }
}

#[test]
fn assistant_is_absent_or_complete_when_the_receipt_is_unavailable() {
    for published in [false, true] {
        let dir = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let file = dir.path().join("notes.json");
        let suspended = dir.path().join("hold");
        let mut s = Session::open(dir.path(), binding()).unwrap();
        s.apply("ask", begin()).unwrap();
        let action = generated(1..=2, 1);
        if published {
            s.disk.as_mut().unwrap().fail_sync = true;
        } else {
            fs::rename(&file, &suspended).unwrap();
        }
        assert_eq!(s.apply("batch", action.clone()), Err(Error::Io));
        if !published {
            fs::rename(suspended, file).unwrap();
        }
        assert_eq!(s.apply("ask", begin()), Err(Error::Io));
        assert_eq!(s.apply("batch", action.clone()), Err(Error::Io));
        assert!(s.since(1).unwrap().is_empty() && s.queue.is_empty() && s.ids.is_empty());
        assert!(!s.operations.contains_key("batch"));
        drop(s);
        let snapshot = Session::inspect(dir.path(), &binding()).unwrap().unwrap();
        let suffix = snapshot.since(1).unwrap();
        assert_eq!(suffix.len(), usize::from(published));
        if published {
            assert_eq!(
                suffix[0],
                Entry {
                    sequence: 2,
                    op: "batch".into(),
                    action: action.clone()
                }
            );
        }
        let mut s = Session::open(dir.path(), binding()).unwrap();
        let at = snapshot.revision();
        assert_eq!(s.state(), &State::Idle);
        assert_eq!(
            &s.since(0).unwrap()[..at as usize],
            snapshot.since(0).unwrap()
        );
        assert!(matches!(
            s.since(at).unwrap(),
            [Entry {
                action: Interrupt,
                ..
            }]
        ));
        if published {
            let old = s.apply("batch", action).unwrap();
            assert_eq!(old.sequence, 2);
            assert!(!old.fresh && !old.permits_execution());
            s.apply("next", begin()).unwrap();
            for id in 1..=2 {
                assert_eq!(
                    s.apply("again", generated(id..=id, 2)),
                    Err(Error::Conflict)
                );
            }
        } else {
            assert_eq!(s.apply("batch", action), Err(Error::State));
        }
        assert!(matches!(s.take_execution(), Err(Error::State)));
        println!(
            "Assistant published={published} visible_batches={} reopened_interrupt=1 execution_permits=0",
            suffix.len()
        );
    }
}

#[test]
fn long_history_last_id_conflict_does_not_consume_the_new_batch_or_operation() {
    let mut log = Vec::new();
    for id in 0..2730 {
        for action in [begin(), generated(id..=id, 1), Interrupt] {
            let sequence = log.len() as u64 + 1;
            log.push(Entry {
                sequence,
                op: sequence.to_string(),
                action,
            });
        }
    }
    let mut s = Session::replay(binding(), log).unwrap();
    s.apply("new", begin()).unwrap();
    let before = s.ids.len();
    let conflict = generated((2730..2858).chain([2729]), 2);
    assert_eq!(s.apply("batch", conflict), Err(Error::Conflict));
    assert_eq!(s.ids.len(), before);
    assert!(s.since(8191).unwrap().is_empty() && s.queue.is_empty());
    let receipt = s.apply("batch", generated(2730..2859, 2)).unwrap();
    assert_eq!(receipt.sequence, 8192);
    assert!(receipt.fresh && !receipt.permits_execution());
    assert_eq!(s.ids.len(), before + 129);
    assert_eq!(s.queue.len(), 129);
    s.recover().unwrap();
    assert!(s.queue.is_empty());
    assert_eq!(s.apply("full", begin()), Err(Error::Capacity));
    println!(
        "memory replay=8190 used={before} late_conflict=true corrected_batch=129 receipt=8192 recovery=8193 next=Capacity"
    );
}
