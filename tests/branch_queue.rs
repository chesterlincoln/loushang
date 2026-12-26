use loushang::harness::{
    Action, Binding, Error, ForkPoint, SessionDirectory,
    inputs::{Change, Lane, Request, Status},
};
use std::{fs, os::unix::fs::PermissionsExt};
#[test]
fn the_parent_is_the_only_owner_of_held_input() {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let source = SessionDirectory::scan(root.path()).unwrap();
    let mut parent = source
        .create(Binding {
            session: "parent".into(),
            product: "notes".into(),
            model: "local".into(),
            workspace: "library".into(),
        })
        .unwrap();
    parent.create_inputs().unwrap();
    parent
        .apply(
            "start",
            Action::Begin {
                prompt: "first".into(),
            },
        )
        .unwrap();
    let view = parent.inputs().unwrap();
    let req = Request {
        id: "supplement".into(),
        operator: "clerk".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "queued-secret".into(),
            configuration: "lab".into(),
        },
    };
    parent.change_inputs(&view, req.clone()).unwrap();
    let view = parent.inputs().unwrap();
    let mark = view.checkpoint();
    drop(parent);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("parent").unwrap();
    let mut child = dir.fork(&item, ForkPoint::Tip, "new").unwrap();
    assert_eq!(child.ancestry()[0].entries().len(), 1);
    assert!(
        !fs::read_to_string(root.path().join("new.json"))
            .unwrap()
            .contains("queued-secret")
    );
    let empty = child.create_inputs().unwrap();
    assert!(empty.records().is_empty());
    assert_eq!(empty.verify_prefix(&mark), Err(Error::Stale));
    child
        .apply(
            "start",
            Action::Begin {
                prompt: "different".into(),
            },
        )
        .unwrap();
    assert_eq!(
        child.change_inputs(&view, req.clone()).err(),
        Some(Error::Stale)
    );
    let local = child.inputs().unwrap();
    assert!(child.change_inputs(&local, req).unwrap().fresh);
    drop(child);
    let mut parent = dir.prepare_resume(&item).unwrap().resume().unwrap();
    let current = parent.inputs().unwrap();
    current.verify_prefix(&mark).unwrap();
    assert_eq!(current.status("supplement"), Some(Status::Held));
    assert_eq!(current.records().len(), 1);
}
