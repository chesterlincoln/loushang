use loushang::harness::{Action, Binding, Error, ForkPoint, Session, SessionDirectory, State};
use std::{fs, os::unix::fs::PermissionsExt};

fn library() -> Binding {
    Binding {
        session: "daily".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    }
}
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

#[test]
fn published_empty_root_with_incomplete_marker_can_finish() {
    let d = home();
    drop(Session::open(d.path(), library()).unwrap());
    let log = d.path().join("daily.json");
    let original = fs::read(&log).unwrap();
    let marker = d.path().join("daily.lock");
    fs::write(&marker, b"").unwrap();
    let reopened = Session::open(d.path(), library()).unwrap();
    assert_eq!(reopened.state(), &State::Idle);
    assert!(reopened.since(0).unwrap().is_empty());
    assert_eq!(fs::read(marker).unwrap(), b"1");
    assert_eq!(fs::read(log).unwrap(), original);
}

fn active_with_missing_proof(remove: bool) {
    let d = home();
    let mut writer = Session::open(d.path(), library()).unwrap();
    writer.create_inputs().unwrap();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: "按日汇总".into(),
            },
        )
        .unwrap();
    drop(writer);
    let marker = d.path().join("daily.lock");
    if remove {
        fs::remove_file(&marker).unwrap();
    } else {
        fs::write(&marker, b"").unwrap();
    }
    let read = |name: &str| fs::read(d.path().join(name)).unwrap();
    let original_log = read("daily.json");
    let original_queue = read("daily.inputs");
    let index = SessionDirectory::scan(d.path()).unwrap();
    let item = index.summary("daily").unwrap();
    assert!(index.prepare_resume(&item).is_err());
    let result = Session::open(d.path(), library());
    assert_eq!(result.err(), Some(Error::Stale));
    assert_eq!(index.summary("daily").unwrap().state(), &State::Running);
    assert_eq!(read("daily.json"), original_log);
    assert_eq!(read("daily.inputs"), original_queue);
    if remove {
        assert!(!marker.exists());
    } else {
        assert!(fs::read(marker).unwrap().is_empty());
    }
}

#[test]
fn active_queue_with_an_empty_marker_must_not_resume() {
    active_with_missing_proof(false);
}
#[test]
fn active_queue_without_marker_must_not_resume() {
    active_with_missing_proof(true);
}

#[test]
fn empty_local_branch_keeps_its_published_ancestor() {
    let d = home();
    let mut parent = Session::open(d.path(), library()).unwrap();
    parent
        .apply(
            "start",
            Action::Begin {
                prompt: "盘点".into(),
            },
        )
        .unwrap();
    parent.apply("stop", Action::Interrupt).unwrap();
    drop(parent);
    let index = SessionDirectory::scan(d.path()).unwrap();
    let item = index.summary("daily").unwrap();
    let fork = index.fork(&item, ForkPoint::Tip, "weekly").unwrap();
    let binding = fork.binding().clone();
    let original = fork.ancestry().to_vec();
    assert_eq!(original[0].entries().len(), 2);
    drop(fork);
    let path = d.path().join("weekly.json");
    let bytes = fs::read(&path).unwrap();
    fs::write(d.path().join("weekly.lock"), b"").unwrap();
    let result = Session::open(d.path(), binding).unwrap();
    assert!(result.since(0).unwrap().is_empty());
    assert!(result.ancestry() == original);
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(fs::read(d.path().join("weekly.lock")).unwrap(), b"1");
}

#[test]
fn a_queue_alone_is_not_a_new_session() {
    let d = home();
    let mut writer = Session::open(d.path(), library()).unwrap();
    writer.create_inputs().unwrap();
    drop(writer);
    let marker = d.path().join("daily.lock");
    let log = d.path().join("daily.json");
    let queue = d.path().join("daily.inputs");
    let bytes = fs::read(&queue).unwrap();
    fs::remove_file(&log).unwrap();
    assert_eq!(
        Session::open(d.path(), library()).err(),
        Some(Error::Corrupt)
    );
    fs::write(&marker, b"").unwrap();
    assert_eq!(Session::open(d.path(), library()).err(), Some(Error::Stale));
    assert_eq!(fs::read(&marker).unwrap(), b"");
    fs::remove_file(&marker).unwrap();
    assert_eq!(Session::open(d.path(), library()).err(), Some(Error::Stale));
    assert!(!marker.exists() && !log.exists());
    assert_eq!(fs::read(queue).unwrap(), bytes);
}

#[test]
fn previous_local_actions_cannot_be_the_first_publication() {
    let d = home();
    let mut writer = Session::open(d.path(), library()).unwrap();
    writer.rename("title", 0, "汇总").unwrap();
    drop(writer);
    let marker = d.path().join("daily.lock");
    let log = d.path().join("daily.json");
    let original = fs::read(&log).unwrap();
    fs::write(&marker, b"").unwrap();
    assert_eq!(Session::open(d.path(), library()).err(), Some(Error::Stale));
    assert_eq!(fs::read(&marker).unwrap(), b"");
    fs::remove_file(&marker).unwrap();
    assert_eq!(Session::open(d.path(), library()).err(), Some(Error::Stale));
    assert!(!marker.exists());
    assert_eq!(fs::read(log).unwrap(), original);
}

#[test]
fn an_empty_reservation_requires_exclusive_access() {
    use std::fs::File;
    let d = home();
    let path = d.path().join("daily.lock");
    let writer = File::create_new(&path).unwrap();
    writer.try_lock().unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
    assert_eq!(
        Session::open(d.path(), library()).err(),
        Some(Error::Denied)
    );
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(Session::open(d.path(), library()).err(), Some(Error::Busy));
    assert!(!d.path().join("daily.json").exists());
    drop(writer);
    let first = Session::open(d.path(), library()).unwrap();
    assert_eq!(first.state(), &State::Idle);
    assert_eq!(fs::read(path).unwrap(), b"1");
}

#[test]
fn orphaned_files_still_require_private_access() {
    for (name, empty) in [
        ("daily.json", false),
        ("daily.inputs", false),
        ("daily.inputs", true),
    ] {
        let d = home();
        let path = d.path().join(name);
        let marker = d.path().join("daily.lock");
        if empty {
            fs::write(&marker, b"").unwrap();
            fs::set_permissions(&marker, fs::Permissions::from_mode(0o600)).unwrap();
        }
        fs::write(&path, b"private").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();
        assert_eq!(
            Session::open(d.path(), library()).err(),
            Some(Error::Denied),
            "{name}, empty={empty}"
        );
        assert_eq!(fs::read(path).unwrap(), b"private");
        if empty {
            assert_eq!(fs::read(marker).unwrap(), b"");
        } else {
            assert!(!marker.exists());
        }
    }
}

#[test]
fn linked_or_occupied_names_preserve_the_original() {
    let d = home();
    let path = d.path().join("daily.json");
    let marker = d.path().join("daily.lock");
    let source = d.path().join("other");
    fs::write(&source, b"untouched").unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o600)).unwrap();
    fs::hard_link(&source, &path).unwrap();
    assert_eq!(
        Session::open(d.path(), library()).err(),
        Some(Error::Denied)
    );
    assert!(!marker.exists());
    assert_eq!(fs::read(&source).unwrap(), b"untouched");
    fs::remove_file(&path).unwrap();
    fs::create_dir(&marker).unwrap();
    assert_eq!(Session::open(d.path(), library()).err(), Some(Error::Io));
    assert!(marker.is_dir());
    assert!(!path.exists());
}

#[test]
fn valid_writer_can_resume_but_invalid_initial_data_cannot_mark() {
    let d = home();
    let mut writer = Session::open(d.path(), library()).unwrap();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: "weekly".into(),
            },
        )
        .unwrap();
    drop(writer);
    let resumed = Session::open(d.path(), library()).unwrap();
    assert_eq!(resumed.since(1).unwrap()[0].action, Action::Interrupt);
    drop(resumed);
    let marker = d.path().join("daily.lock");
    let log = d.path().join("daily.json");
    fs::write(&marker, b"").unwrap();
    let mut changed = library();
    changed.model = "other".into();
    assert_eq!(Session::open(d.path(), changed).err(), Some(Error::Binding));
    assert_eq!(fs::read(&marker).unwrap(), b"");
    fs::write(&log, b"broken").unwrap();
    assert_eq!(
        Session::open(d.path(), library()).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(fs::read(marker).unwrap(), b"");
    assert_eq!(fs::read(log).unwrap(), b"broken");
}
