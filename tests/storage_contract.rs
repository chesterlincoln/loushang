use loushang::harness::{Action, Binding, Error, Session, State};
use std::{fs, os::unix::fs::PermissionsExt, path::Path};

fn source() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn binding() -> Binding {
    Binding {
        session: "notes".into(),
        product: "report".into(),
        workspace: "library".into(),
        model: "lab".into(),
    }
}
fn approval() -> Action {
    Action::Decide {
        proposal: 3,
        approve: true,
        version: "1".into(),
        now: 1,
    }
}
fn executing(root: &Path) -> Session {
    let mut s = Session::open(root, binding()).unwrap();
    s.apply(
        "start",
        Action::Begin {
            prompt: "写入".into(),
        },
    )
    .unwrap();
    s.apply(
        "plan",
        Action::Assistant {
            text: String::new(),
            calls: vec!["write".into()],
        },
    )
    .unwrap();
    s.apply(
        "propose",
        Action::Propose {
            call: "write".into(),
            summary: "写入摘要".into(),
            version: "1".into(),
            expires: 100,
        },
    )
    .unwrap();
    assert!(s.apply("yes", approval()).unwrap().permits_execution());
    s
}
fn result(n: usize) -> Action {
    Action::Result {
        call: "write".into(),
        content: format!("字节\n\"{}", "x".repeat(n)),
        failed: false,
    }
}
#[test]
fn result_accounts_for_the_whole_log_and_keeps_the_closeout_reserve() {
    const MAX: u64 = 32 * 1024 * 1024 - 8192;
    let sample = source();
    let mut measuring = executing(sample.path());
    measuring.apply("ack", result(0)).unwrap();
    let overhead = fs::metadata(sample.path().join("notes.json"))
        .unwrap()
        .len();
    let fill = usize::try_from(MAX - overhead).unwrap();
    let d = source();
    let mut w = executing(d.path());
    let log = d.path().join("notes.json");
    let original = fs::read(&log).unwrap();
    assert_eq!(w.apply("ack", result(fill + 1)), Err(Error::Capacity));
    assert_eq!(fs::read(&log).unwrap(), original);
    assert!(w.since(4).unwrap().is_empty());
    assert_eq!(w.state(), &State::Executing("write".into()));
    let prior = w.apply("yes", approval()).unwrap();
    assert_eq!(prior.sequence, 4);
    assert!(!prior.fresh && !prior.permits_execution());
    let receipt = w.apply("ack", result(fill)).unwrap();
    assert!(receipt.fresh);
    assert_eq!(receipt.sequence, 5);
    assert_eq!(fs::metadata(&log).unwrap().len(), MAX);
    drop(w);
    let mut reopened = Session::open(d.path(), binding()).unwrap();
    assert!(
        matches!(reopened.since(4).unwrap(),[f,i] if f.action==result(fill) && i.action==Action::Interrupt)
    );
    assert_eq!(reopened.state(), &State::Idle);
    let original_approval = reopened.apply("yes", approval()).unwrap();
    assert!(!original_approval.fresh && !original_approval.permits_execution());
}

#[test]
fn orphan_checks_preserve_the_first_problem() {
    let d = source();
    let root = d.path();
    drop(Session::open(root, binding()).unwrap());
    let lock = root.join("notes.lock");
    let queue = root.join("notes.inputs");
    let log = root.join("notes.json");
    let original = fs::read(&log).unwrap();
    fs::remove_file(&lock).unwrap();
    fs::write(&queue, b"unverified").unwrap();
    fs::set_permissions(&queue, fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(Session::open(root, binding()).err(), Some(Error::Stale));
    assert!(!lock.exists());
    fs::write(&lock, b"").unwrap();
    fs::set_permissions(&lock, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(Session::open(root, binding()).err(), Some(Error::Denied));
    assert_eq!(fs::read(lock).unwrap(), b"");
    assert_eq!(fs::read(queue).unwrap(), b"unverified");
    assert_eq!(fs::read(log).unwrap(), original);
}

#[test]
fn read_only_access_does_not_keep_the_writer_alive() {
    let d = source();
    let root = d.path();
    let open = || Session::open(root, binding());
    let chmod = |mode| fs::set_permissions(root, fs::Permissions::from_mode(mode)).unwrap();
    let start = || Action::Begin {
        prompt: "hello".into(),
    };
    chmod(0o500);
    let denied = open().err();
    chmod(0o700);
    assert_eq!(denied, Some(Error::Denied));
    assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    let mut w = open().unwrap();
    chmod(0o500);
    let read = Session::inspect(root, &binding());
    let write = w.apply("new", start());
    chmod(0o700);
    assert!(read.unwrap().unwrap().find("new").is_none());
    assert_eq!(write, Err(Error::Io));
    assert_eq!(w.apply("again", start()), Err(Error::Io));
    drop(w);
    assert!(open().unwrap().since(0).unwrap().is_empty());
}

#[test]
fn inspect_reports_wrong_binding_before_bad_digest() {
    let d = source();
    drop(Session::open(d.path(), binding()).unwrap());
    let f = d.path().join("notes.json");
    let original = fs::read_to_string(&f).unwrap();
    let edited = original.replace("library", "archive");
    assert_ne!(original, edited);
    fs::write(&f, &edited).unwrap();
    assert_eq!(
        Session::inspect(d.path(), &binding()).err(),
        Some(Error::Binding)
    );
    let other = Binding {
        workspace: "archive".into(),
        ..binding()
    };
    assert_eq!(
        Session::inspect(d.path(), &other).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(fs::read_to_string(f).unwrap(), edited);
}

#[test]
fn ordinary_bytes_include_the_envelope() {
    const MAX: u64 = 28 * 1024 * 1024;
    let begin = |size| Action::Begin {
        prompt: format!("计算\n{}", "x".repeat(size)),
    };
    let sample = source();
    Session::open(sample.path(), binding())
        .unwrap()
        .apply("start", begin(0))
        .unwrap();
    let overhead = fs::metadata(sample.path().join("notes.json"))
        .unwrap()
        .len();
    let fill = usize::try_from(MAX - overhead).unwrap();
    for (extra, admitted) in [(1, false), (0, true)] {
        let dir = source();
        let mut session = Session::open(dir.path(), binding()).unwrap();
        let file = dir.path().join("notes.json");
        let previous = fs::read(&file).unwrap();
        let result = session.apply("start", begin(fill + extra));
        if admitted {
            assert_eq!(result.unwrap().sequence, 1);
            assert_eq!(fs::metadata(&file).unwrap().len(), MAX);
            session
                .apply(
                    "finish",
                    Action::Finish {
                        success: false,
                        reason: "end".into(),
                    },
                )
                .unwrap();
        } else {
            assert_eq!(result, Err(Error::Capacity));
            assert_eq!(session.apply("next", begin(1)), Err(Error::Capacity));
            assert_eq!(fs::read(&file).unwrap(), previous);
        }
        assert_eq!(session.state(), &State::Idle);
    }
}

#[test]
fn an_occupied_queue_name_takes_priority_over_directory_capacity() {
    use loushang::harness::SessionDirectory;
    let dir = source();
    let root = dir.path();
    let source = SessionDirectory::scan(root).unwrap();
    for i in 0..4094 {
        fs::write(root.join(i.to_string()), []).unwrap();
    }
    let occupied = root.join("notes.inputs");
    fs::write(&occupied, b"reserved").unwrap();
    assert_eq!(source.create(binding()).err(), Some(Error::Conflict));
    assert_eq!(fs::read(&occupied).unwrap(), b"reserved");
    assert!(!root.join("notes.json").exists());
    assert!(!root.join("notes.lock").exists());
    fs::rename(occupied, root.join("other")).unwrap();
    assert_eq!(source.create(binding()).err(), Some(Error::Capacity));
    fs::remove_file(root.join("other")).unwrap();
    let writer = source.create(binding()).unwrap();
    assert_eq!(writer.state(), &State::Idle);
    assert_eq!(Session::open(root, binding()).err(), Some(Error::Busy));
    drop(writer);
    assert!(
        Session::open(root, binding())
            .unwrap()
            .since(0)
            .unwrap()
            .is_empty()
    );
}
