use loushang::harness::{
    Action, Binding, Error, Session, SessionDirectory, State,
    inputs::{Change, Checkpoint, Lane, Request, Status},
};
use std::{fs, os::unix::fs::PermissionsExt};
use tempfile::TempDir;

fn running() -> (TempDir, SessionDirectory, Session, Checkpoint) {
    running_with("按月汇总")
}

fn running_with(prompt: &str) -> (TempDir, SessionDirectory, Session, Checkpoint) {
    let home = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "report".into(),
        workspace: "library".into(),
        model: "local".into(),
        product: "notes".into(),
    };
    let mut writer = Session::open(home.path(), binding).unwrap();
    let empty = writer.create_inputs().unwrap().checkpoint();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: prompt.into(),
            },
        )
        .unwrap();
    let dir = SessionDirectory::scan(home.path()).unwrap();
    (home, dir, writer, empty)
}

fn edit(id: &str) -> Request {
    Request {
        id: id.into(),
        operator: "editor".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "按馆分组".into(),
            configuration: "v1".into(),
        },
    }
}

#[test]
fn preview_does_not_lock_or_accept_a_later_suffix() {
    let (home, dir, mut writer, empty) = running();
    let item = dir.summary("report").unwrap();
    let select = || dir.prepare_resume(&item).unwrap();
    let first = select();
    let current = writer.inputs().unwrap();
    writer.change_inputs(&current, edit("group")).unwrap();
    let observed = first.preview_inputs(&empty).unwrap();
    assert!(observed.find("group").unwrap().request == edit("group"));
    assert_eq!(observed.status("group"), Some(Status::Queued));
    let mark = observed.checkpoint();
    assert_eq!(select().resume_at_inputs(&mark).err(), Some(Error::Busy));
    let current = writer.inputs().unwrap();
    writer.change_inputs(&current, edit("detail")).unwrap();
    drop(writer);

    let read = |name: &str| fs::read(home.path().join(name)).unwrap();
    let before = (read("report.json"), read("report.inputs"));
    assert_eq!(first.resume_at_inputs(&mark).err(), Some(Error::Stale));
    assert_eq!(select().resume_at_inputs(&empty).err(), Some(Error::Stale));
    assert_eq!((read("report.json"), read("report.inputs")), before);
    assert_eq!(dir.summary("report").unwrap().state(), &State::Running);

    let next = select();
    let view = next.preview_inputs(&mark).unwrap();
    assert_eq!(view.records().len(), 2);
    assert!(view.records()[1].request == edit("detail"));
    let mut resumed = next.resume_at_inputs(&view.checkpoint()).unwrap();
    let retry = resumed.change_inputs(&view, edit("detail")).unwrap();
    assert_eq!((retry.position, retry.fresh), (2, false));
    let mut other = edit("detail");
    other.operator = "other".into();
    assert_eq!(resumed.change_inputs(&view, other), Err(Error::Conflict));
    assert_eq!(read("report.inputs"), before.1);
    let tail = resumed.since(item.revision()).unwrap();
    assert_eq!(tail.len(), 1);
    assert_eq!(tail[0].action, Action::Interrupt);
    let after = resumed.inputs().unwrap();
    assert!(after.checkpoint() == view.checkpoint());
    for id in ["group", "detail"] {
        assert_eq!(after.status(id), Some(Status::Held));
    }
}

#[test]
fn invalid_heads_never_recover_or_create_anything() {
    let (home, dir, mut writer, empty) = running();
    let log = home.path().join("report.json");
    let file = home.path().join("report.inputs");
    let initial = fs::read(&file).unwrap();
    let current = writer.inputs().unwrap();
    writer.change_inputs(&current, edit("group")).unwrap();
    let head = writer.inputs().unwrap().checkpoint();
    drop(writer);
    let history = fs::read(&log).unwrap();
    let item = dir.summary("report").unwrap();
    let reject = |mark: &Checkpoint, err: Error| {
        let selection = dir.prepare_resume(&item).unwrap();
        let prior = fs::read(&file).ok();
        assert_eq!(selection.preview_inputs(mark).err(), Some(err.clone()));
        assert_eq!(selection.resume_at_inputs(mark).err(), Some(err));
        assert_eq!(fs::read(&log).unwrap(), history);
        assert_eq!(fs::read(&file).ok(), prior);
    };
    let mut wrong = head.clone();
    wrong.digest[0] ^= 1;
    reject(&wrong, Error::Stale);
    let mut wrong = head.clone();
    wrong.identity.push('0');
    reject(&wrong, Error::Stale);
    let mut wrong = head.clone();
    wrong.position += 1;
    reject(&wrong, Error::Stale);
    fs::write(&file, initial).unwrap();
    reject(&head, Error::Stale);
    fs::write(&file, b"bad").unwrap();
    reject(&empty, Error::Corrupt);
    fs::write(&file, br#"{"format":999}"#).unwrap();
    reject(&empty, Error::Version);
    fs::write(&file, vec![0; 2 * 1024 * 1024 + 1]).unwrap();
    reject(&empty, Error::Capacity);
    fs::remove_file(&file).unwrap();
    reject(&empty, Error::Stale);
    assert!(!file.exists());
}

#[test]
fn matching_queue_cannot_revive_a_stale_session_selection() {
    let (_home, dir, mut writer, empty) = running();
    let selection = dir.prepare_resume(&dir.summary("report").unwrap()).unwrap();
    writer.apply("stop", Action::Interrupt).unwrap();
    drop(writer);
    assert_eq!(selection.preview_inputs(&empty).err(), Some(Error::Stale));
    assert_eq!(selection.resume_at_inputs(&empty).err(), Some(Error::Stale));
}

#[test]
fn preview_is_not_a_new_writer_even_at_an_unchanged_leaf() {
    let (_home, dir, mut writer, empty) = running();
    let current = writer.inputs().unwrap();
    writer.change_inputs(&current, edit("group")).unwrap();
    writer.apply("stop", Action::Interrupt).unwrap();
    drop(writer);
    let selection = dir.prepare_resume(&dir.summary("report").unwrap()).unwrap();
    let observed = selection.preview_inputs(&empty).unwrap();
    let mut resumed = selection.resume_at_inputs(&observed.checkpoint()).unwrap();
    let cancel = Request {
        id: "undo".into(),
        operator: "editor".into(),
        change: Change::Withdraw {
            target: "group".into(),
        },
    };
    assert_eq!(
        resumed.change_inputs(&observed, cancel.clone()),
        Err(Error::Stale)
    );
    let fresh = resumed.inputs().unwrap();
    assert_eq!(observed.leaf(), fresh.leaf());
    resumed.change_inputs(&fresh, cancel).unwrap();
    drop(resumed);
    let selection = dir.prepare_resume(&dir.summary("report").unwrap()).unwrap();
    let verified = selection.preview_inputs(&observed.checkpoint()).unwrap();
    assert_eq!(verified.status("group"), Some(Status::Withdrawn(2)));
    let mut resumed = selection.resume_at_inputs(&verified.checkpoint()).unwrap();
    assert_eq!(
        resumed.inputs().unwrap().status("group"),
        Some(Status::Withdrawn(2))
    );
}

#[test]
fn a_valid_queue_for_a_different_prompt_does_not_match_this_history() {
    let (other, _index, mut writer, _) = running_with("按季度汇总");
    let current = writer.inputs().unwrap();
    writer.change_inputs(&current, edit("group")).unwrap();
    let foreign = writer.inputs().unwrap().checkpoint();
    drop(writer);
    let (home, dir, writer, _) = running();
    drop(writer);
    let log = home.path().join("report.json");
    let history = fs::read(&log).unwrap();
    let bytes = fs::read(other.path().join("report.inputs")).unwrap();
    let path = home.path().join("report.inputs");
    fs::write(&path, &bytes).unwrap();
    let selected = dir.prepare_resume(&dir.summary("report").unwrap()).unwrap();
    assert_eq!(
        selected.preview_inputs(&foreign).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(
        selected.resume_at_inputs(&foreign).err(),
        Some(Error::Corrupt)
    );
    assert_eq!(fs::read(log).unwrap(), history);
    assert_eq!(fs::read(path).unwrap(), bytes);
}

#[test]
fn read_only_source_supports_preview_but_never_recovers_the_session() {
    if rustix::process::geteuid().is_root() {
        return;
    }
    let (home, dir, writer, empty) = running();
    let item = dir.summary("report").unwrap();
    drop(writer);
    let log = home.path().join("report.json");
    let original = fs::read(&log).unwrap();
    let selected = dir.prepare_resume(&item).unwrap();
    fs::set_permissions(home.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let preview = selected.preview_inputs(&empty);
    let failure = selected.resume_at_inputs(&empty).err();
    fs::set_permissions(home.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(preview.unwrap().checkpoint() == empty);
    assert_eq!(failure, Some(Error::Denied));
    assert_eq!(fs::read(log).unwrap(), original);
    let writer = dir
        .prepare_resume(&item)
        .unwrap()
        .resume_at_inputs(&empty)
        .unwrap();
    assert_eq!(writer.state(), &State::Idle);
}

#[test]
fn the_first_read_after_takeover_must_remember_the_confirmed_withdrawal() {
    let (home, dir, mut writer, _) = running();
    let queue = home.path().join("report.inputs");
    let log = home.path().join("report.json");
    let view = writer.inputs().unwrap();
    writer.change_inputs(&view, edit("detail")).unwrap();
    let prior = fs::read(&queue).unwrap();
    let accepted = writer.inputs().unwrap();
    writer
        .change_inputs(
            &accepted,
            Request {
                id: "cancel".into(),
                operator: "editor".into(),
                change: Change::Withdraw {
                    target: "detail".into(),
                },
            },
        )
        .unwrap();
    let mark = writer.inputs().unwrap().checkpoint();
    let confirmed = fs::read(&queue).unwrap();
    drop(writer);
    let item = dir.summary("report").unwrap();
    let mut owner = dir
        .prepare_resume(&item)
        .unwrap()
        .resume_at_inputs(&mark)
        .unwrap();
    let recovered = fs::read(&log).unwrap();
    fs::write(&queue, &prior).unwrap();
    let stale = owner.inputs();
    assert_eq!(stale.err(), Some(Error::Stale));
    assert_eq!(
        owner.change_inputs(&view, edit("detail")),
        Err(Error::Stale)
    );
    assert_eq!(fs::read(&log).unwrap(), recovered);
    assert_eq!(fs::read(&queue).unwrap(), prior);
    fs::write(&queue, &confirmed).unwrap();
    let current = owner.inputs().unwrap();
    assert!(current.checkpoint() == mark);
    assert_eq!(current.status("detail"), Some(Status::Withdrawn(2)));
    assert_eq!(current.leaf(), 2);
    assert_eq!(current.turn(), None);
}

#[test]
fn an_empty_session_cannot_recreate_a_lost_queue_after_takeover() {
    let home = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let dir = SessionDirectory::scan(home.path()).unwrap();
    let mut s = dir
        .create(Binding {
            session: "report".into(),
            product: "notes".into(),
            model: "local".into(),
            workspace: "library".into(),
        })
        .unwrap();
    let trusted = s.create_inputs().unwrap().checkpoint();
    drop(s);
    let dir = SessionDirectory::scan(home.path()).unwrap();
    let item = dir.summary("report").unwrap();
    let mut writer = dir
        .prepare_resume(&item)
        .unwrap()
        .resume_at_inputs(&trusted)
        .unwrap();
    let queue = home.path().join("report.inputs");
    let saved = home.path().join("saved");
    fs::rename(&queue, &saved).unwrap();
    assert_eq!(writer.create_inputs().err(), Some(Error::Stale));
    assert!(!queue.exists());
    fs::rename(saved, &queue).unwrap();
    assert!(writer.inputs().unwrap().checkpoint() == trusted);
}

#[test]
fn an_exact_retry_must_recheck_the_queue_before_returning_an_old_receipt() {
    for missing in [false, true] {
        let (home, dir, mut writer, _) = running();
        let original = writer.inputs().unwrap();
        let request = edit("group");
        let admitted = writer.change_inputs(&original, request.clone()).unwrap();
        let mark = writer.inputs().unwrap().checkpoint();
        drop(writer);
        let item = dir.summary("report").unwrap();
        let mut owner = dir
            .prepare_resume(&item)
            .unwrap()
            .resume_at_inputs(&mark)
            .unwrap();
        let queue = home.path().join("report.inputs");
        let log = home.path().join("report.json");
        let history = fs::read(&log).unwrap();
        let saved = home.path().join("saved");
        fs::rename(&queue, &saved).unwrap();
        if !missing {
            fs::write(&queue, b"invalid").unwrap();
            fs::set_permissions(&queue, fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert_eq!(
            owner.change_inputs(&original, request.clone()),
            Err(Error::Stale)
        );
        if missing {
            assert_eq!(
                fs::metadata(&queue).unwrap_err().kind(),
                std::io::ErrorKind::NotFound
            );
        } else {
            assert_eq!(fs::read(&queue).unwrap(), b"invalid");
        }
        fs::rename(&saved, &queue).unwrap();
        use std::os::unix::fs::MetadataExt;
        // A duplicate admission must not republish even identical queue bytes.
        let pinned = fs::File::open(&queue).unwrap();
        let before = fs::read(&queue).unwrap();
        let retry = owner.change_inputs(&original, request).unwrap();
        let held = pinned.metadata().unwrap();
        let current = fs::metadata(&queue).unwrap();
        assert_eq!((held.dev(), held.ino()), (current.dev(), current.ino()));
        assert_eq!(fs::read(&queue).unwrap(), before);
        assert_eq!(retry.position, admitted.position);
        assert!(!retry.fresh);
        let view = owner.inputs().unwrap();
        assert!(view.checkpoint() == mark);
        assert_eq!(view.status("group"), Some(Status::Held));
        assert_eq!(fs::read(&log).unwrap(), history);
    }
}
