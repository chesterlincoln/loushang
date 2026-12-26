use loushang::harness::{
    Action, Binding, Error, SessionDirectory, State,
    inputs::{Change, Lane, Request, Status},
};
use loushang::production::transcript::{Format, export};
use std::os::unix::fs::PermissionsExt;

#[test]
fn queued_steering_cannot_become_a_new_turn_or_a_shared_message() {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let b = Binding {
        session: "a".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: "local".into(),
    };
    let mut writer = dir.create(b.clone()).unwrap();
    writer.create_inputs().unwrap();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: "private".into(),
            },
        )
        .unwrap();
    let current = writer.inputs().unwrap();
    let pending = Request {
        id: "revision".into(),
        operator: "librarian".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "embargoed".into(),
            configuration: "policy1".into(),
        },
    };
    writer.change_inputs(&current, pending.clone()).unwrap();
    let mark = writer.inputs().unwrap().checkpoint();
    assert_eq!(
        writer.inputs().unwrap().status("revision"),
        Some(Status::Queued)
    );
    drop(writer);
    assert_eq!(dir.create(b.clone()).err(), Some(Error::Conflict));
    let now = SessionDirectory::scan(root.path()).unwrap();
    let summary = now.summary("a").unwrap();
    let view = now.preview(&summary).unwrap();
    assert_eq!(view.state(), &State::Running);
    for format in [Format::Html, Format::JsonLines] {
        let data = export(&view, format).unwrap();
        assert!(!data.contains("embargoed") && !data.contains("private"));
    }
    let mut handoff = now.prepare_resume(&summary).unwrap().resume().unwrap();
    let queue = handoff.inputs().unwrap();
    queue.verify_prefix(&mark).unwrap();
    assert!(queue.find("revision").unwrap().request == pending);
    assert_eq!(queue.status("revision"), Some(Status::Held));
    handoff
        .apply(
            "other",
            Action::Begin {
                prompt: "new task".into(),
            },
        )
        .unwrap();
    assert_eq!(
        handoff.inputs().unwrap().status("revision"),
        Some(Status::Held)
    );
    drop(handoff);
    std::fs::remove_file(root.path().join("a.json")).unwrap();
    std::fs::remove_file(root.path().join("a.lock")).unwrap();
    assert_eq!(dir.create(b).err(), Some(Error::Conflict));
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
}
