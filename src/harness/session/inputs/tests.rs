use super::super::Action;
use super::*;
use std::os::unix::fs::PermissionsExt;
#[test]
fn failed_confirmation_after_publish_requires_reopen() {
    let d = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let b = Binding {
        session: "s".into(),
        product: "p".into(),
        model: "m".into(),
        workspace: "w".into(),
    };
    let mut s = Session::open(d.path(), b.clone()).unwrap();
    s.create_inputs().unwrap();
    s.apply(
        "b",
        Action::Begin {
            prompt: "collect".into(),
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    let req = Request {
        id: "id".into(),
        operator: "person".into(),
        change: Change::Submit {
            text: "sort".into(),
            configuration: "local".into(),
            lane: Lane::Steering,
        },
    };
    s.disk.as_mut().unwrap().fail_sync = true;
    assert_eq!(s.change_inputs(&v, req.clone()), Err(Error::Io));
    s.disk.as_mut().unwrap().fail_sync = false;
    assert_eq!(s.change_inputs(&v, req.clone()), Err(Error::Io));
    assert_eq!(s.apply("interrupt", Action::Interrupt), Err(Error::Io));
    drop(s);
    let mut s = Session::open(d.path(), b).unwrap();
    assert_eq!(
        s.change_inputs(&v, req),
        Ok(Receipt {
            position: 1,
            fresh: false
        })
    );
    let view = s.inputs().unwrap();
    assert_eq!(view.records().len(), 1);
    assert_eq!(view.status("id"), Some(Status::Held));
}

fn empty() -> (tempfile::TempDir, Session) {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let writer = Session::open(
        dir.path(),
        Binding {
            session: "s".into(),
            product: "p".into(),
            model: "m".into(),
            workspace: "w".into(),
        },
    )
    .unwrap();
    (dir, writer)
}
fn resume(dir: &tempfile::TempDir) -> Session {
    let index = crate::harness::SessionDirectory::scan(dir.path()).unwrap();
    let summary = index.summary("s").unwrap();
    index.prepare_resume(&summary).unwrap().resume().unwrap()
}
fn accepted(s: &mut Session) -> View {
    s.create_inputs().unwrap();
    s.apply(
        "b",
        Action::Begin {
            prompt: "compile".into(),
        },
    )
    .unwrap();
    let v = s.inputs().unwrap();
    s.change_inputs(
        &v,
        Request {
            id: "a".into(),
            operator: "owner".into(),
            change: Change::Submit {
                lane: Lane::FollowUp,
                text: "test".into(),
                configuration: "debug".into(),
            },
        },
    )
    .unwrap();
    s.inputs().unwrap()
}
fn withdraw() -> Request {
    Request {
        id: "w".into(),
        operator: "owner".into(),
        change: Change::Withdraw { target: "a".into() },
    }
}
#[test]
fn failed_creation_confirmation_recovers_the_original_queue() {
    let (dir, mut s) = empty();
    s.disk.as_mut().unwrap().fail_sync = true;
    assert!(matches!(s.create_inputs(), Err(Error::Io)));
    assert!(matches!(s.inputs(), Err(Error::Io)));
    let bytes = std::fs::read(dir.path().join("s.inputs")).unwrap();
    drop(s);
    let mut recovered = resume(&dir);
    assert!(recovered.inputs().unwrap().records().is_empty());
    assert!(matches!(recovered.create_inputs(), Err(Error::Conflict)));
    assert_eq!(std::fs::read(dir.path().join("s.inputs")).unwrap(), bytes);
}
#[test]
fn lost_withdrawal_confirmation_across_h06() {
    let (dir, mut s) = empty();
    let base = accepted(&mut s);
    s.disk.as_mut().unwrap().fail_sync = true;
    assert_eq!(s.change_inputs(&base, withdraw()), Err(Error::Io));
    s.disk.as_mut().unwrap().fail_sync = false;
    assert!(matches!(s.inputs(), Err(Error::Io)));
    drop(s);
    let mut recovered = resume(&dir);
    let current = recovered.inputs().unwrap();
    current.verify_prefix(&base.checkpoint()).unwrap();
    let proof = current.find("w").unwrap();
    assert!(proof.request == withdraw());
    assert_eq!((proof.turn, proof.leaf), (base.turn(), base.leaf()));
    assert_ne!(current.turn(), proof.turn);
    assert_eq!(current.status("a"), Some(Status::Withdrawn(2)));
    assert_eq!(
        recovered.change_inputs(&base, withdraw()),
        Ok(Receipt {
            position: 2,
            fresh: false
        })
    );
    assert_eq!(recovered.inputs().unwrap().records().len(), 2);
}
#[test]
fn unexpected_file_before_publish_is_never_overwritten() {
    let (dir, mut s) = empty();
    let path = dir.path().join("s.inputs");
    // A competing name appears between prepare and publication.
    let mut tmp = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
    std::io::Write::write_all(&mut tmp, b"other").unwrap();
    tmp.persist(&path).unwrap();
    let disk = s.disk.as_ref().unwrap();
    for expected in [None, Some(&b"before"[..])] {
        assert_eq!(disk.replace_inputs(expected, b"after"), Err(Error::Stale));
        assert_eq!(std::fs::read(&path).unwrap(), b"other");
    }
    assert!(matches!(s.create_inputs(), Err(Error::Conflict)));
}
#[test]
fn replacement_after_publication_fences_create_and_withdraw() {
    for create in [true, false] {
        let (dir, mut s) = empty();
        let prior = (!create).then(|| accepted(&mut s));
        s.disk.as_mut().unwrap().replace_after_publish = true;
        if let Some(base) = prior {
            assert_eq!(s.change_inputs(&base, withdraw()), Err(Error::Io));
        } else {
            assert!(matches!(s.create_inputs(), Err(Error::Io)));
        }
        assert!(matches!(s.inputs(), Err(Error::Io)));
        drop(s);
        assert!(matches!(resume(&dir).inputs(), Err(Error::Corrupt)));
    }
}
#[test]
fn malformed_history_with_valid_digest_is_rejected() {
    let (dir, mut s) = empty();
    let mut base = accepted(&mut s);
    let mut duplicate = base.find("a").unwrap().clone();
    duplicate.position = 2;
    let envelope = Arc::make_mut(&mut base.file);
    envelope.push(duplicate);
    let bad = envelope.encode().unwrap();
    drop(s);
    std::fs::write(dir.path().join("s.inputs"), bad).unwrap();
    assert!(matches!(resume(&dir).inputs(), Err(Error::Corrupt)));
}

#[test]
fn rehashed_withdrawal_before_target_and_wrong_turn_are_rejected() {
    for fault in ["withdraw-first", "wrong-turn", "wrong-position"] {
        let (dir, mut s) = empty();
        let accepted = accepted(&mut s);
        s.change_inputs(&accepted, withdraw()).unwrap();
        let current = s.inputs().unwrap();
        let mut first = current.find("a").unwrap().clone();
        let mut second = current.find("w").unwrap().clone();
        match fault {
            "withdraw-first" => std::mem::swap(&mut first.request, &mut second.request),
            "wrong-turn" => first.turn = Some(2),
            "wrong-position" => second.position = 9,
            _ => unreachable!(),
        }
        let mut forged = View::empty(s.binding().clone()).unwrap();
        let envelope = Arc::make_mut(&mut forged.file);
        envelope.push(first);
        envelope.push(second);
        let bad = envelope.encode().unwrap();
        // Envelope validation alone must succeed. Only semantic replay rejects it.
        View::decode(&bad, s.binding()).unwrap();
        drop(s);
        std::fs::write(dir.path().join("s.inputs"), bad).unwrap();
        assert!(
            matches!(resume(&dir).inputs(), Err(Error::Corrupt)),
            "{fault}"
        );
    }
}

#[test]
fn input_reservation_excludes_creation_until_its_file_is_dropped() {
    let (dir, mut s) = empty();
    let index = crate::harness::SessionDirectory::scan(dir.path()).unwrap();
    let next = Binding {
        session: "other".into(),
        ..s.binding().clone()
    };
    let reservation = s
        .disk
        .as_ref()
        .unwrap()
        .reserve_input_name(&mut s.poisoned)
        .unwrap();
    assert!(matches!(index.create(next.clone()), Err(Error::Busy)));
    drop(reservation);
    index.create(next).unwrap();
}

fn ready_to_commit() -> (tempfile::TempDir, Session, Request, View) {
    let (dir, mut writer) = empty();
    let request = accepted(&mut writer).find("a").unwrap().request.clone();
    writer
        .apply(
            "reply",
            Action::Assistant {
                text: "ready".into(),
                calls: vec![],
            },
        )
        .unwrap();
    let base = writer.inputs().unwrap();
    (dir, writer, request, base)
}

#[test]
fn loss_of_access_before_commit_preserves_both_files_and_holds_the_request() {
    use std::fs::{Permissions, read, set_permissions};

    let (dir, mut writer, request, base) = ready_to_commit();
    let files = || ["s.json", "s.inputs"].map(|name| read(dir.path().join(name)).unwrap());
    let before = files();
    let mark = base.checkpoint();
    set_permissions(dir.path(), Permissions::from_mode(0o500)).unwrap();
    let attempt = writer.commit_input(&base, &request);
    set_permissions(dir.path(), Permissions::from_mode(0o700)).unwrap();

    assert_eq!(attempt, Err(Error::Io));
    assert_eq!(writer.commit_input(&base, &request), Err(Error::Io));
    assert!(writer.since(2).unwrap().is_empty());
    drop(writer);
    let directory = crate::harness::SessionDirectory::scan(dir.path()).unwrap();
    let selected = directory
        .prepare_resume(&directory.summary("s").unwrap())
        .unwrap();
    let preview = selected.preview_inputs(&mark).unwrap();
    assert_eq!(preview.status("a"), Some(Status::Queued));
    assert!(files() == before);

    let mut resumed = selected.resume_at_inputs(&mark).unwrap();
    let held = resumed.inputs().unwrap();
    assert!(held.checkpoint() == mark);
    assert_eq!(held.status("a"), Some(Status::Held));
    assert!(held.find("a").unwrap().request == request);
    assert_eq!(held.committed().count(), 0);
    assert_eq!(resumed.since(2).unwrap().len(), 1);
    assert_eq!(resumed.since(2).unwrap()[0].action, Action::Interrupt);
    assert!(files()[1] == before[1]);
}

#[test]
fn uncertain_commit_is_reconciled_once_at_the_original_position() {
    let (dir, mut writer, request, base) = ready_to_commit();
    let mark = base.checkpoint();
    writer.disk.as_mut().unwrap().fail_sync = true;
    assert_eq!(writer.commit_input(&base, &request), Err(Error::Io));
    assert_eq!(writer.since(2).unwrap(), &[]);
    writer.disk.as_mut().unwrap().fail_sync = false;
    assert_eq!(writer.commit_input(&base, &request), Err(Error::Io));
    drop(writer);
    let directory = crate::harness::SessionDirectory::scan(dir.path()).unwrap();
    let selected = directory
        .prepare_resume(&directory.summary("s").unwrap())
        .unwrap();
    let preview = selected.preview_inputs(&mark).unwrap();
    assert_eq!(preview.status("a"), Some(Status::Committed(3)));
    assert!(preview.find("a").unwrap().request == request);
    let mut resumed = selected.resume_at_inputs(&mark).unwrap();
    let checked = resumed.inputs().unwrap();
    assert!(checked.checkpoint() == mark);
    assert_eq!(checked.committed().count(), 1);
    assert_eq!(checked.status("a"), Some(Status::Committed(3)));
    assert_eq!(resumed.commit_input(&checked, &request), Err(Error::State));
    assert_eq!(resumed.since(3).unwrap().len(), 1);
    assert_eq!(resumed.since(3).unwrap()[0].action, Action::Interrupt);
}
