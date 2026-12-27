//! Fail one operation on the same inode. Leave other writers and tests alone.
use super::super::{
    History, Journal, Revision, inspect_tracked,
    tests::{Fixture, SOURCE, attempt, finish},
};
use super::{Error, File, Mode, NAME, OFlags, SAFE, Slot, openat};
use std::fs;

#[derive(Clone, Copy, Debug)]
enum Fault {
    Append,
    Sync,
    Readback,
}

impl Fault {
    fn arm(self, slot: &mut Slot) {
        let flags = match self {
            Self::Append => OFlags::RDONLY,
            Self::Sync => OFlags::PATH,
            Self::Readback => OFlags::WRONLY | OFlags::APPEND,
        };
        let fd = openat(&slot.root.0, NAME, SAFE | flags, Mode::empty()).unwrap();
        // Linux rejects fsync on O_PATH. Only substitute that descriptor
        // for sync, so the preceding append really reaches the file.
        match self {
            Self::Sync => slot.sync_override = Some(File::from(fd)),
            _ => slot.file = File::from(fd),
        }
        slot.check().unwrap();
    }
}

#[derive(Clone, Copy, Debug)]
enum Side {
    Data,
    Control,
}

#[test]
fn failed_io_fences_the_writer_even_when_a_complete_frame_is_visible() {
    for (fault, side, tail) in [
        (Fault::Append, Side::Data, Tail::Unchanged),
        (Fault::Append, Side::Control, Tail::DataOnly),
        (Fault::Sync, Side::Data, Tail::DataOnly),
        (Fault::Sync, Side::Control, Tail::Complete),
        (Fault::Readback, Side::Data, Tail::DataOnly),
        (Fault::Readback, Side::Control, Tail::Complete),
    ] {
        for closing in [false, true] {
            let record = if closing { "terminal" } else { "preparation" };
            eprintln!("{record} {side:?} {fault:?}");
            exercise(fault, side, tail, closing);
        }
    }
}

fn exercise(fault: Fault, side: Side, tail: Tail, closing: bool) {
    let (roots, mut writer) = Fixture::tracked();
    let start = writer.confirmed();
    let prepare = |w: &mut Journal| w.append_input([3; 32], &attempt("first"));
    if closing {
        prepare(&mut writer).unwrap();
    }
    let floor = writer.revision().unwrap();
    let files = || [0, 1].map(|n| fs::read(roots.path(n)).unwrap());
    let before = files();
    fault.arm(match side {
        Side::Data => &mut writer.files.data,
        Side::Control => &mut writer.files.control,
    });
    if closing {
        assert_eq!(finish(&mut writer, start), Err(Error::Unconfirmed));
    } else {
        assert_eq!(prepare(&mut writer), Err(Error::Unconfirmed));
    }
    let after = files();
    let issue = closing.then_some(Error::Unconfirmed);
    assert!(writer.fenced());
    assert_eq!(writer.closure_error(), issue);
    if closing {
        assert_eq!(finish(&mut writer, start), Err(Error::Fenced));
    }
    assert_eq!(
        writer.append_input([4; 32], &attempt("next")),
        Err(Error::Fenced)
    );
    assert_eq!(writer.closure_error(), issue);
    assert_eq!(writer.confirmed(), floor.prepared);
    assert!(writer.revision() == Some(floor));
    drop(writer);
    tail.check_bytes(&before, &after);
    tail.reopen(&roots, floor, closing);
    assert_eq!(files(), after);
}

#[derive(Clone, Copy, PartialEq)]
enum Tail {
    Unchanged,
    DataOnly,
    Complete,
}

impl Tail {
    fn check_bytes(self, before: &[Vec<u8>; 2], after: &[Vec<u8>; 2]) {
        for (original, current) in before.iter().zip(after) {
            assert!(current.starts_with(original));
        }
        assert_eq!(after[0] != before[0], self != Self::Unchanged);
        assert_eq!(after[1] != before[1], self == Self::Complete);
    }

    fn reopen(self, roots: &Fixture, floor: Revision, closing: bool) {
        let read = inspect_tracked(SOURCE, floor, &roots.data, &roots.control);
        let expected = match self {
            Self::Unchanged => {
                let history = read.unwrap();
                assert!(history.observed() == floor);
                if closing {
                    assert!(history.outcome(floor.prepared).unwrap().is_none());
                }
                return;
            }
            Self::DataOnly => {
                assert_eq!(read.err(), Some(Error::Corrupt));
                Error::Corrupt
            }
            Self::Complete => {
                check_extra_record(read.unwrap(), floor, closing);
                Error::Diverged
            }
        };
        assert_eq!(
            Journal::resume_tracked(SOURCE, floor, &roots.data, &roots.control).unwrap_err(),
            expected
        );
    }
}

fn check_extra_record(history: History, floor: Revision, closing: bool) {
    let tip = history.observed();
    assert_eq!(tip.number, floor.number + 1);
    assert_ne!(tip.seal, floor.seal);
    assert_eq!(tip.prepared, history.preparations().observed());
    let outcome = history.outcome(tip.prepared).unwrap();
    if closing {
        assert_eq!(tip.prepared, floor.prepared);
        let terminal = outcome.unwrap();
        assert!(terminal.revision() == tip);
        assert_eq!(terminal.preparations(), &[floor.prepared]);
        assert_eq!(terminal.outcome().call_id, "first");
    } else {
        assert_eq!(tip.prepared.count, floor.prepared.count + 1);
        let snapshot = history.preparations().read(tip.prepared).unwrap();
        assert_eq!(snapshot.input().call_id(), "first");
        assert!(outcome.is_none());
    }
}
