// 仅注入已知的发布前分配故障。真实 Io 可能发生在写后，必须停用写者并核实原件。
use crate::harness::identity::during_outage;
use crate::harness::{
    Action, Binding, Entry, Error, ResumeSelection, Session, SessionDirectory, State,
    inputs::{Change, Lane, Request, Status, View},
};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
use tempfile::TempDir;

fn origin() -> Binding {
    Binding {
        session: "draft".into(),
        product: "reports".into(),
        workspace: "local".into(),
        model: "offline".into(),
    }
}

fn fresh() -> (TempDir, Session) {
    let home = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let directory = SessionDirectory::scan(home.path()).unwrap();
    let writer = directory.create(origin()).unwrap();
    (home, writer)
}

#[test]
fn failed_creation_leaves_an_empty_session_and_releases_the_reservation() {
    let (home, mut writer) = fresh();
    let failed = during_outage(|| writer.create_inputs());
    assert_eq!(failed.err(), Some(Error::Io));
    assert_eq!(writer.inputs().err(), Some(Error::Stale));
    let snapshot = Session::inspect(home.path(), &origin()).unwrap().unwrap();
    assert_eq!(snapshot.revision(), 0);
    let mark = writer.create_inputs().unwrap().checkpoint();
    assert_eq!(mark.position, 0);
    let duplicate = during_outage(|| writer.create_inputs());
    assert_eq!(duplicate.err(), Some(Error::Conflict));
    assert!(writer.inputs().unwrap().checkpoint() == mark);
}

fn admitted() -> (TempDir, Session, Request, View) {
    let (home, mut writer) = fresh();
    let empty = writer.create_inputs().unwrap().checkpoint();
    let start = Action::Begin {
        prompt: "起草周报".into(),
    };
    writer.apply("start", start).unwrap();
    let request = Request {
        id: "scope".into(),
        operator: "owner".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "仅列已验收项目".into(),
            configuration: "local".into(),
        },
    };
    let base = writer.inputs().unwrap();
    assert!(base.checkpoint() == empty);
    let receipt = writer.change_inputs(&base, request.clone()).unwrap();
    assert!(receipt.fresh);
    let view = writer.inputs().unwrap();
    view.verify_prefix(&empty).unwrap();
    assert_eq!(view.status(&request.id), Some(Status::Queued));
    assert!(view.find(&request.id).unwrap().request == request);
    (home, writer, request, view)
}

fn reply(writer: &mut Session) -> View {
    let answer = Action::Assistant {
        text: "初稿已完成".into(),
        calls: vec![],
    };
    writer.apply("reply", answer).unwrap();
    writer.inputs().unwrap()
}

fn check_original<'a>(
    directory: &'a SessionDirectory,
    history: &[Entry],
    original: &View,
) -> ResumeSelection<'a> {
    let item = directory.summary(&origin().session).unwrap();
    let selected = directory.prepare_resume(&item).unwrap();
    assert_eq!(selected.snapshot().binding(), &origin());
    assert_eq!(selected.snapshot().since(0).unwrap(), history);
    let mark = original.checkpoint();
    let seen = selected.preview_inputs(&mark).unwrap();
    assert!(seen.checkpoint() == mark);
    assert!(seen.records() == original.records());
    assert_eq!(seen.status("scope"), Some(Status::Queued));
    assert_eq!(seen.committed().count(), 0);
    selected
}

#[test]
fn admission_checks_precede_allocation_and_the_same_input_commits_once() {
    let (home, mut writer, request, early) = admitted();
    let invalid = during_outage(|| writer.commit_input(&early, &request));
    assert_eq!(invalid, Err(Error::State));
    let ready = reply(&mut writer);
    let history = writer.since(0).unwrap().to_vec();
    let stale = during_outage(|| writer.commit_input(&early, &request));
    assert_eq!(stale, Err(Error::Stale));
    let mut changed = request.clone();
    changed.operator = "other".into();
    let conflict = during_outage(|| writer.commit_input(&ready, &changed));
    assert_eq!(conflict, Err(Error::Conflict));
    let failed = during_outage(|| writer.commit_input(&ready, &request));
    assert_eq!(failed, Err(Error::Io));

    let directory = SessionDirectory::scan(home.path()).unwrap();
    drop(check_original(&directory, &history, &early));
    assert_eq!(writer.since(0).unwrap(), history);
    let current = writer.inputs().unwrap();
    assert!(current.checkpoint() == early.checkpoint());
    let sequence = writer.commit_input(&current, &request).unwrap();
    assert_eq!(sequence, 3);
    let committed = writer.inputs().unwrap();
    assert_eq!(writer.commit_input(&committed, &request), Err(Error::State));
    assert_eq!(writer.since(2).unwrap().len(), 1);
    drop(writer);
    let item = directory.summary(&origin().session).unwrap();
    let selected = directory.prepare_resume(&item).unwrap();
    let seen = during_outage(|| selected.preview_inputs(&early.checkpoint())).unwrap();
    assert!(seen.checkpoint() == early.checkpoint());
    assert_eq!(seen.status(&request.id), Some(Status::Committed(sequence)));
    assert!(seen.committed().eq([(sequence, &early.records()[0])]));
}

#[test]
fn failed_takeover_keeps_the_pending_request_until_verified_interruption() {
    let (home, writer, request, pending) = admitted();
    let history = writer.since(0).unwrap().to_vec();
    let mark = pending.checkpoint();
    drop(writer);
    let directory = SessionDirectory::scan(home.path()).unwrap();
    let select = || check_original(&directory, &history, &pending);
    let mut wrong = mark.clone();
    wrong.digest[0] ^= 1;
    let stale = during_outage(|| select().resume_at_inputs(&wrong));
    assert_eq!(stale.err(), Some(Error::Stale));
    let failed = during_outage(|| select().resume_at_inputs(&mark));
    assert_eq!(failed.err(), Some(Error::Io));
    let mut resumed = select().resume_at_inputs(&mark).unwrap();
    let after = resumed.inputs().unwrap();
    assert!(after.checkpoint() == mark);
    assert_eq!(after.status(&request.id), Some(Status::Held));
    assert_eq!(resumed.state(), &State::Idle);
    let tail = resumed.since(pending.leaf()).unwrap();
    assert_eq!(tail.len(), 1);
    assert_eq!(tail[0].action, Action::Interrupt);
}

#[test]
fn full_writer_checks_capacity_after_allocation_without_consuming_input() {
    let (_home, mut writer, request, _) = admitted();
    let ready = reply(&mut writer);
    writer.full = true;
    assert_eq!(
        during_outage(|| writer.commit_input(&ready, &request)),
        Err(Error::Io)
    );
    assert_eq!(writer.commit_input(&ready, &request), Err(Error::Capacity));
    assert!(writer.since(ready.leaf()).unwrap().is_empty());
    assert_eq!(
        writer.inputs().unwrap().status(&request.id),
        Some(Status::Queued)
    );
}
