use loushang::harness::{
    Action, Binding, Error, Session, SessionDirectory, State,
    inputs::{Change, Lane, Request, Status},
};
use std::{
    fs,
    os::unix::{
        ffi::OsStrExt,
        fs::{PermissionsExt, symlink},
    },
    sync::Barrier,
    thread,
};
use tempfile::TempDir;

fn source() -> TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn binding(id: &str) -> Binding {
    Binding {
        session: id.into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    }
}
fn count(dir: &TempDir) -> usize {
    fs::read_dir(dir.path())
        .unwrap()
        .map(Result::unwrap)
        .count()
}
fn fill(dir: &TempDir, target: usize) {
    // Every entry counts, including directories, dangling links and non-UTF-8 names.
    fs::create_dir(dir.path().join("other")).unwrap();
    symlink("missing", dir.path().join("link")).unwrap();
    fs::write(
        dir.path().join(std::ffi::OsStr::from_bytes(b"\xff")),
        b"keep",
    )
    .unwrap();
    for n in count(dir)..target {
        fs::write(dir.path().join(format!("file-{n}")), []).unwrap();
    }
    assert_eq!(count(dir), target);
}
fn select(d: &TempDir, id: &str) -> Session {
    let index = SessionDirectory::scan(d.path()).unwrap();
    let item = index.summary(id).unwrap();
    index.prepare_resume(&item).unwrap().resume().unwrap()
}
fn queue(s: &mut Session) {
    s.apply(
        "start",
        Action::Begin {
            prompt: "write".into(),
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    let receipt = s
        .change_inputs(
            &v,
            Request {
                id: "q".into(),
                operator: "host".into(),
                change: Change::Submit {
                    lane: Lane::Steering,
                    configuration: "v1".into(),
                    text: "group".into(),
                },
            },
        )
        .unwrap();
    assert!(receipt.fresh && receipt.position == 1);
}
#[test]
fn full_directory_refuses_before_publish_and_preserves_every_session() {
    let d = source();
    let index = SessionDirectory::scan(d.path()).unwrap();
    let mut a = index.create(binding("a")).unwrap();
    drop(index.create(binding("b")).unwrap());
    fill(&d, 4096);
    let names = || {
        fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let original = names();
    assert!(matches!(a.create_inputs(), Err(Error::Capacity)));
    assert_eq!(original, names());
    assert!(!d.path().join("a.inputs").exists());
    assert!(matches!(a.inputs(), Err(Error::Stale)));
    assert!(a.rename("rename", 0, "still usable").unwrap().fresh);
    drop(a);
    assert_eq!(select(&d, "a").since(0).unwrap().len(), 1);
    assert_eq!(select(&d, "b").state(), &State::Idle);
    assert_eq!(original, names());
}
#[test]
fn one_remaining_name_supports_update_interruption_withdrawal_and_reselection() {
    let d = source();
    let mut s = SessionDirectory::scan(d.path())
        .unwrap()
        .create(binding("a"))
        .unwrap();
    fill(&d, 4095);
    let first = s.create_inputs().unwrap().checkpoint();
    assert_eq!(count(&d), 4096);
    assert!(matches!(s.create_inputs(), Err(Error::Conflict)));
    let guard = fs::File::open(d.path()).unwrap();
    guard.try_lock().unwrap();
    queue(&mut s);
    let known = s.inputs().unwrap();
    known.verify_prefix(&first).unwrap();
    assert_eq!(known.status("q"), Some(Status::Queued));
    drop(s);
    let mut resumed = select(&d, "a");
    let recovered = resumed.inputs().unwrap();
    recovered.verify_prefix(&known.checkpoint()).unwrap();
    assert_eq!(recovered.status("q"), Some(Status::Held));
    assert_eq!(resumed.since(1).unwrap()[0].action, Action::Interrupt);
    let receipt = resumed
        .change_inputs(
            &recovered,
            Request {
                id: "w".into(),
                operator: "host".into(),
                change: Change::Withdraw { target: "q".into() },
            },
        )
        .unwrap();
    assert!(receipt.fresh && receipt.position == 2);
    drop(guard);
    drop(resumed);
    assert_eq!(count(&d), 4096);
    let check = select(&d, "a").inputs().unwrap();
    assert_eq!(check.status("q"), Some(Status::Withdrawn(2)));
    assert_eq!(check.find("w").unwrap().turn, None);
    assert_eq!(check.find("w").unwrap().leaf, 2);
    assert_eq!(count(&d), 4096);
}
#[test]
fn busy_preflight_is_per_source_and_never_poisons_session() {
    let d = source();
    let index = SessionDirectory::scan(d.path()).unwrap();
    let mut a = index.create(binding("a")).unwrap();
    let gate = fs::File::open(d.path()).unwrap();
    gate.try_lock().unwrap();
    assert!(matches!(a.create_inputs(), Err(Error::Busy)));
    assert!(matches!(index.create(binding("b")), Err(Error::Busy)));
    assert_eq!(count(&d), 2);
    let other = source();
    SessionDirectory::scan(other.path())
        .unwrap()
        .create(binding("a"))
        .unwrap()
        .create_inputs()
        .unwrap();
    drop(gate);
    a.create_inputs().unwrap();
    let mut b = index.create(binding("b")).unwrap();
    b.create_inputs().unwrap();
    assert_eq!(count(&d), 6);
}
#[test]
fn h08_and_queue_contend_for_two_remaining_names() {
    let d = source();
    let index = SessionDirectory::scan(d.path()).unwrap();
    let mut a = index.create(binding("a")).unwrap();
    fill(&d, 4094);
    let start = Barrier::new(2);
    let (one, two) = thread::scope(|scope| {
        let new_session = scope.spawn(|| {
            start.wait();
            index.create(binding("b"))
        });
        start.wait();
        (a.create_inputs(), new_session.join().unwrap())
    });
    match (one, two) {
        (Ok(_), Err(Error::Busy | Error::Capacity)) => {
            assert_eq!(count(&d), 4095);
            assert!(matches!(index.create(binding("c")), Err(Error::Capacity)));
            assert!(!d.path().join("b.lock").exists());
            queue(&mut a);
            eprintln!("one-name admission won");
        }
        (Err(Error::Busy | Error::Capacity), Ok(b)) => {
            assert_eq!(count(&d), 4096);
            assert!(matches!(a.create_inputs(), Err(Error::Capacity)));
            assert!(!d.path().join("a.inputs").exists());
            a.rename("rename", 0, "available").unwrap();
            drop(b);
            assert_eq!(select(&d, "b").state(), &State::Idle);
            eprintln!("two-name admission won");
        }
        _ => panic!("exactly one creator must fit"),
    }
    drop(a);
    assert_eq!(select(&d, "a").state(), &State::Idle);
    assert!(count(&d) <= 4096);
}
#[test]
fn separate_queue_writers_compete_for_one_remaining_name() {
    let d = source();
    let index = SessionDirectory::scan(d.path()).unwrap();
    let mut a = index.create(binding("a")).unwrap();
    let mut b = index.create(binding("b")).unwrap();
    fill(&d, 4095);
    let start = Barrier::new(2);
    let (left, right) = thread::scope(|scope| {
        let other = scope.spawn(|| {
            start.wait();
            b.create_inputs()
        });
        start.wait();
        (a.create_inputs(), other.join().unwrap())
    });
    match (left, right) {
        (Ok(_), Err(Error::Capacity | Error::Busy)) => {
            assert!(matches!(b.create_inputs(), Err(Error::Capacity)))
        }
        (Err(Error::Capacity | Error::Busy), Ok(_)) => {
            assert!(matches!(a.create_inputs(), Err(Error::Capacity)))
        }
        _ => panic!("one name cannot admit two queues"),
    }
    assert_eq!(count(&d), 4096);
    drop((a, b));
    assert_eq!(
        select(&d, "a").inputs().is_ok() as u8 + select(&d, "b").inputs().is_ok() as u8,
        1
    );
}

#[test]
fn earlier_queue_consumes_one_of_the_two_slots_seen_by_an_old_scan() {
    let d = source();
    let index = SessionDirectory::scan(d.path()).unwrap();
    let mut s = index.create(binding("a")).unwrap();
    fill(&d, 4094);
    let before = SessionDirectory::scan(d.path()).unwrap();
    s.create_inputs().unwrap();
    assert!(matches!(before.create(binding("b")), Err(Error::Capacity)));
    assert_eq!(count(&d), 4095);
    assert!(!d.path().join("b.lock").exists());
    assert!(!d.path().join("b.json").exists());
    queue(&mut s);
    drop(s);
    assert_eq!(
        select(&d, "a").inputs().unwrap().status("q"),
        Some(Status::Held)
    );
}
