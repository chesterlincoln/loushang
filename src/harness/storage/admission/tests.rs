//! Pause a real creator on its own thread. Every other thread, including the
//! contender, runs the unchanged admission path.
use crate::harness::{Binding, Error, SessionDirectory, State};
use std::{cell::RefCell, fs, os::unix::fs::PermissionsExt, sync::mpsc, thread, time::Duration};

const LIMIT: Duration = Duration::from_secs(15);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::harness::storage) enum Stage {
    Before,
    Verified,
}
struct Probe {
    reached: mpsc::Sender<Stage>,
    release: mpsc::Receiver<()>,
}
thread_local! {
    static PROBE: RefCell<Option<Probe>> = const { RefCell::new(None) };
}
pub(in crate::harness::storage) fn pause(stage: Stage) {
    PROBE.with_borrow(|probe| {
        if let Some(probe) = probe {
            probe.reached.send(stage).unwrap();
            probe.release.recv_timeout(LIMIT).unwrap();
        }
    });
}

fn interleave(queue_first: bool) {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let index = SessionDirectory::scan(dir.path()).unwrap();
    let binding = |id: &str| Binding {
        session: id.into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    };
    let mut local = Some(index.create(binding("a")).unwrap());
    for n in 0..4092 {
        fs::write(dir.path().join(n.to_string()), []).unwrap();
    }
    let (reached, stage) = mpsc::channel();
    let (advance, release) = mpsc::channel();
    // The winner uses an independently opened source. A pre-reserved
    // Session writer is moved to the thread that attempts queue creation.
    let other = SessionDirectory::scan(dir.path()).unwrap();
    let worker = if queue_first { local.take() } else { None };
    let mut writer = thread::scope(|scope| {
        let task = scope.spawn(move || {
            PROBE.with(|p| p.replace(Some(Probe { reached, release })));
            if let Some(mut owner) = worker {
                owner.create_inputs().unwrap();
                Some(owner)
            } else {
                other.create(binding("b")).unwrap();
                None
            }
        });
        for wanted in [Stage::Before, Stage::Verified] {
            assert_eq!(stage.recv_timeout(LIMIT).unwrap(), wanted);
            let filename = if queue_first { "a.inputs" } else { "b.json" };
            assert_eq!(
                dir.path().join(filename).exists(),
                wanted == Stage::Verified
            );
            if queue_first {
                assert!(matches!(index.create(binding("b")), Err(Error::Busy)));
            } else {
                assert!(matches!(
                    local.as_mut().unwrap().create_inputs(),
                    Err(Error::Busy)
                ));
            }
            advance.send(()).unwrap();
        }
        task.join().unwrap().or(local).unwrap()
    });
    if queue_first {
        assert!(matches!(index.create(binding("b")), Err(Error::Capacity)));
        assert!(writer.inputs().unwrap().records().is_empty());
        assert!(!dir.path().join("b.lock").exists());
    } else {
        assert!(matches!(writer.create_inputs(), Err(Error::Capacity)));
        assert!(!dir.path().join("a.inputs").exists());
    }
    assert_eq!(writer.state(), &State::Idle);
    assert_eq!(
        fs::read_dir(dir.path()).unwrap().count(),
        if queue_first { 4095 } else { 4096 }
    );
    SessionDirectory::scan(dir.path()).unwrap();
}

#[test]
fn queue_excludes_creation_before_and_after_publication() {
    interleave(true);
}
#[test]
fn creation_excludes_queue_before_and_after_publication() {
    interleave(false);
}
