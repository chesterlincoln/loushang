//! Exercise the real whole-file save and reopen paths without 8190 separate fsyncs.
use super::*;
use std::{fs, os::unix::fs::PermissionsExt, time::Instant};

#[test]
fn long_disk_history_preserves_cross_batch_legacy_ids_and_the_last_slot() {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let key = |id: usize, n: usize| format!("{id:064x}.{n:064x}");
    let submit = |calls| Assistant {
        text: String::new(),
        calls,
    };
    let mut log = Vec::new();
    for index in 0..2730 {
        // Two distinct historical calls shared a protocol ID across batches.
        let call = key(index.max(1), index);
        for action in [begin(), submit(vec![call]), Interrupt] {
            let sequence = log.len() as u64 + 1;
            log.push(Entry {
                sequence,
                op: sequence.to_string(),
                action,
            });
        }
    }
    let mut disk = storage::Storage::open(dir.path(), &binding()).unwrap();
    disk.save(&binding(), &log, None).unwrap();
    drop(disk);
    let mut writer = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(writer.since(0).unwrap(), log);
    writer.apply("new", begin()).unwrap();
    let fresh: Vec<_> = (2730..2858).map(|id| key(id, 0)).collect();
    let started = Instant::now();
    for old in [1, 2729] {
        let mut conflict = fresh.clone();
        conflict[127] = key(old, 9000);
        assert!(writer.reuses_driver_id(&conflict));
        assert_eq!(
            writer.apply("batch", submit(conflict)),
            Err(Error::Conflict)
        );
    }
    assert!(!writer.reuses_driver_id(&fresh));
    let elapsed = started.elapsed();
    let ack = writer.apply("batch", submit(fresh)).unwrap();
    assert_eq!(ack.sequence, 8192);
    assert!(ack.fresh && !ack.permits_execution());
    drop(writer);
    let mut reopened = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(reopened.state(), &State::Idle);
    assert!(matches!(
        reopened.since(8192).unwrap(),
        [Entry {
            action: Interrupt,
            ..
        }]
    ));
    assert_eq!(reopened.apply("full", begin()), Err(Error::Capacity));
    println!(
        "disk history=8190 batch=128 two_conflicts_and_driver_check={elapsed:?} recovered=8193 bytes={}",
        fs::metadata(dir.path().join("notes.json")).unwrap().len()
    );
}

#[test]
fn oversized_result_keeps_the_intent_and_a_near_limit_result_is_recoverable() {
    const LIMIT: usize = 32 * 1024 * 1024;
    for oversize in [true, false] {
        let (dir, binding, mut s) = pending_save();
        let approval = Decide {
            proposal: 3,
            approve: true,
            version: "one".into(),
            now: 1,
        };
        assert!(
            s.apply("approved", approval.clone())
                .unwrap()
                .permits_execution()
        );
        let length = if oversize { LIMIT } else { LIMIT - 10240 };
        let status = s.apply(
            "result",
            Action::Result {
                call: "save".into(),
                failed: false,
                content: "x".repeat(length),
            },
        );
        if oversize {
            assert_eq!(status, Err(Error::Capacity));
            assert!(s.since(4).unwrap().is_empty());
        } else {
            assert_eq!(status.unwrap().sequence, 5);
        }
        drop(s);
        let mut reopened = Session::open(dir.path(), binding).unwrap();
        let bytes = fs::metadata(dir.path().join("sync.json")).unwrap().len() as usize;
        assert!(bytes <= LIMIT);
        if oversize {
            assert_eq!(reopened.state(), &State::Unresolved("save".into()));
            assert!(matches!(
                reopened.since(4).unwrap(),
                [Entry {
                    action: Interrupt,
                    ..
                }]
            ));
        } else {
            assert!(bytes > LIMIT - 10240);
            assert_eq!(reopened.state(), &State::Idle);
            assert!(matches!(reopened.since(4).unwrap(),
                [Entry{action:Action::Result{content,..},..},Entry{action:Interrupt,..}] if content.len()==length));
        }
        let retry = reopened.apply("approved", approval).unwrap();
        assert!(!retry.fresh && !retry.permits_execution());
        println!(
            "result input={length} oversize={oversize} after_recovery={bytes} state={:?}",
            reopened.state()
        );
    }
}
