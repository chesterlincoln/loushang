use loushang::harness::{
    Action::*, Binding, Error, ForkPoint::*, Session, SessionDirectory, State,
};
use std::{fs, os::unix::fs::PermissionsExt};
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn binding(id: &str) -> Binding {
    Binding {
        session: id.into(),
        product: "notes".into(),
        model: "local".into(),
        workspace: "library".into(),
    }
}
fn pending(root: &std::path::Path) -> Session {
    let mut s = SessionDirectory::scan(root)
        .unwrap()
        .create(binding("parent"))
        .unwrap();
    s.rename("title", 0, "Sensitive").unwrap();
    s.apply(
        "user",
        Begin {
            prompt: "private".into(),
        },
    )
    .unwrap();
    s.apply(
        "reply",
        Assistant {
            text: "plan".into(),
            calls: vec!["run".into()],
        },
    )
    .unwrap();
    s.apply(
        "intent",
        Propose {
            call: "run".into(),
            summary: "check".into(),
            version: "version1".into(),
            expires: 5,
        },
    )
    .unwrap();
    s
}
fn approve() -> loushang::harness::Action {
    Decide {
        proposal: 4,
        approve: true,
        version: "version1".into(),
        now: 1,
    }
}
#[test]
fn selected_prefix_is_not_a_new_execution() {
    let root = home();
    let writer = pending(root.path());
    let original = writer.since(0).unwrap().to_vec();
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("parent").unwrap();
    let file = root.path().join("parent.json");
    let before = fs::read(&file).unwrap();
    assert_eq!(dir.fork(&item, Tip, "child").err(), Some(Error::Busy));
    drop(writer);
    for (id, point, len) in [
        ("blank", Before(1), 0),
        ("prior", Before(4), 3),
        ("reply", At(3), 3),
        ("child", Tip, 4),
    ] {
        let mut child = dir.fork(&item, point, id).unwrap();
        assert_eq!(child.binding(), &binding(id));
        assert_eq!(child.ancestry().len(), 1);
        let segment = &child.ancestry()[0];
        assert_eq!(segment.session(), "parent");
        assert_eq!(segment.revision(), 4);
        assert_eq!(segment.entries(), &original[..len]);
        assert_eq!(child.title(), None);
        assert_eq!(child.state(), &State::Idle);
        assert!(child.since(0).unwrap().is_empty());
        assert_eq!(child.apply("confirm", approve()).err(), Some(Error::State));
        let snapshot = Session::inspect(root.path(), &binding(id))
            .unwrap()
            .unwrap();
        assert_eq!(snapshot.revision(), 0);
        assert!(snapshot.find("user").is_none());
        assert_eq!(snapshot.ancestry()[0].entries(), &original[..len]);
        let receipt = child
            .apply(
                "user",
                Begin {
                    prompt: "new route".into(),
                },
            )
            .unwrap();
        assert!(receipt.fresh);
        assert_eq!(receipt.sequence, 1);
    }
    assert_eq!(fs::read(file).unwrap(), before);
    assert_eq!(dir.preview(&item).unwrap().state(), &State::Pending(4));
}
#[test]
fn nested_fork_retains_its_own_copy_across_resume() {
    let root = home();
    drop(pending(root.path()));
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let mut child = dir
        .fork(&dir.summary("parent").unwrap(), At(2), "child")
        .unwrap();
    child.rename("title", 0, "second").unwrap();
    drop(child);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let c = dir.summary("child").unwrap();
    assert_eq!(dir.preview(&c).unwrap().ancestry()[0].entries().len(), 2);
    drop(dir.fork(&c, Tip, "grandchild").unwrap());
    fs::remove_file(root.path().join("parent.json")).unwrap();
    fs::remove_file(root.path().join("parent.lock")).unwrap();
    assert_eq!(dir.fork(&c, Tip, "parent").err(), Some(Error::Conflict));
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let summary = dir.summary("grandchild").unwrap();
    let mut resumed = dir.prepare_resume(&summary).unwrap().resume().unwrap();
    assert_eq!(resumed.title(), None);
    let parts = resumed.ancestry();
    assert_eq!(parts.len(), 2);
    assert_eq!(
        (parts[0].session(), parts[1].session()),
        ("parent", "child")
    );
    assert_eq!(
        parts[0].entries()[1].action,
        Begin {
            prompt: "private".into()
        }
    );
    assert_eq!(
        parts[1].entries()[0].action,
        Rename {
            expected: 0,
            name: "second".into()
        }
    );
    resumed.rename("title", 0, "third").unwrap();
    drop(resumed);
    let reopened = Session::open(root.path(), binding("grandchild")).unwrap();
    assert_eq!(reopened.title(), Some("third"));
    assert_eq!(reopened.ancestry().len(), 2);
}
#[test]
fn invalid_stale_and_cross_scan_requests_reserve_nothing() {
    let root = home();
    let source = SessionDirectory::scan(root.path()).unwrap();
    let mut s = source.create(binding("a")).unwrap();
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let old = dir.summary("a").unwrap();
    s.rename("title", 0, "new").unwrap();
    drop(s);
    assert_eq!(dir.fork(&old, Tip, "b").err(), Some(Error::Stale));
    let current = dir.summary("a").unwrap();
    assert_eq!(source.fork(&current, Tip, "b").err(), Some(Error::Stale));
    for point in [At(0), Before(0), At(2), Before(u64::MAX)] {
        assert_eq!(dir.fork(&current, point, "b").err(), Some(Error::Invalid));
    }
    assert_eq!(dir.fork(&current, Tip, "a").err(), Some(Error::Conflict));
    assert_eq!(dir.fork(&current, Tip, ".").err(), Some(Error::Binding));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
    drop(dir.fork(&current, Tip, "b").unwrap());
    assert_eq!(dir.fork(&current, Tip, "b").err(), Some(Error::Conflict));
}
#[test]
fn failed_effect_cannot_be_evaded_by_selecting_an_earlier_position() {
    let root = home();
    let mut s = pending(root.path());
    assert!(s.apply("approved", approve()).unwrap().permits_execution());
    drop(s);
    for expected in [
        State::Executing("run".into()),
        State::Unresolved("run".into()),
    ] {
        let dir = SessionDirectory::scan(root.path()).unwrap();
        let item = dir.summary("parent").unwrap();
        assert_eq!(item.state(), &expected);
        assert_eq!(dir.fork(&item, Before(1), "b").err(), Some(Error::State));
        assert_eq!(dir.preview(&item).unwrap().state(), &expected);
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        drop(dir.prepare_resume(&item).unwrap().resume().unwrap());
    }
}
#[test]
fn empty_tip_and_depth_limit() {
    let root = home();
    drop(
        SessionDirectory::scan(root.path())
            .unwrap()
            .create(binding("0"))
            .unwrap(),
    );
    for i in 0..=32 {
        let dir = SessionDirectory::scan(root.path()).unwrap();
        let item = dir.summary(&i.to_string()).unwrap();
        assert_eq!(dir.fork(&item, Before(1), "no").err(), Some(Error::Invalid));
        let result = dir.fork(&item, Tip, &(i + 1).to_string());
        if i == 32 {
            assert_eq!(result.err(), Some(Error::Capacity));
        } else {
            assert_eq!(result.unwrap().ancestry().len(), i + 1);
        }
    }
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 66);
}

#[test]
fn a_previous_approval_remains_private_history_after_the_parent_completes() {
    let root = home();
    let mut s = pending(root.path());
    assert!(s.apply("approved", approve()).unwrap().permits_execution());
    s.apply(
        "outcome",
        Result {
            call: "run".into(),
            content: "checked".into(),
            failed: false,
        },
    )
    .unwrap();
    s.apply(
        "finish",
        Finish {
            success: true,
            reason: "done".into(),
        },
    )
    .unwrap();
    drop(s);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let mut child = dir
        .fork(&dir.summary("parent").unwrap(), At(5), "second")
        .unwrap();
    assert_eq!(child.apply("approved", approve()).err(), Some(Error::State));
    assert_eq!(child.state(), &State::Idle);
    assert_eq!(child.ancestry()[0].entries()[4].action, approve());
    drop(child);
    let view = Session::inspect(root.path(), &binding("second"))
        .unwrap()
        .unwrap();
    assert!(view.find("approved").is_none());
    assert_eq!(view.ancestry()[0].revision(), 7);
    assert_eq!(view.ancestry()[0].entries().len(), 5);
    assert_eq!(view.revision(), 0);
}

#[test]
fn a_large_archive_is_rejected_before_any_reservation() {
    let root = home();
    let mut s = Session::open(root.path(), binding("big")).unwrap();
    s.apply(
        "a",
        Begin {
            prompt: "x".repeat(16 * 1024 * 1024),
        },
    )
    .unwrap();
    drop(s);
    let dir = SessionDirectory::scan(root.path()).unwrap();
    let item = dir.summary("big").unwrap();
    assert_eq!(dir.fork(&item, Tip, "child").err(), Some(Error::Capacity));
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
    let child = dir.fork(&item, Before(1), "child").unwrap();
    assert!(child.ancestry()[0].entries().is_empty());
    assert_eq!(child.ancestry()[0].revision(), 1);
}
