use loushang::hosting::{Error, WorkspaceRoots};
use std::{
    fs::{self, File, Permissions},
    os::unix::fs::PermissionsExt,
    path::Path,
};
fn temporary() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    for name in ["project", "state", "retired"] {
        let p = d.path().join(name);
        fs::create_dir(&p).unwrap();
        fs::set_permissions(&p, Permissions::from_mode(0o700)).unwrap();
    }
    d
}
#[test]
fn lease_revokes_and_release_waits_for_every_owner() {
    let d = temporary();
    let p = d.path();
    let r = WorkspaceRoots::open(p.join("project"), p.join("state"), &[]).unwrap();
    let lease = r.state_dir().unwrap();
    lease
        .confirm(&File::open(p.join("state")).unwrap())
        .unwrap();
    let saved = r.clone();
    r.revoke();
    assert!(matches!(lease.metadata(), Err(Error::Conflict)));
    assert_eq!(
        lease.confirm(&File::open(p.join("state")).unwrap()),
        Err(Error::Conflict)
    );
    let (e, r) = r.try_release().err().unwrap();
    assert_eq!(e, Error::Busy);
    drop(saved);
    let (e, r) = r.try_release().err().unwrap();
    assert_eq!(e, Error::Busy);
    drop(lease);
    assert!(r.try_release().is_ok());
}
#[test]
fn retained_active_and_spare_objects_are_distinct_and_sticky() {
    let d = temporary();
    let p = d.path();
    let (project, state, backup) = (p.join("project"), p.join("state"), p.join("retired"));
    for extras in [
        vec![state.as_path()],
        vec![backup.as_path(), backup.as_path()],
    ] {
        assert!(matches!(
            WorkspaceRoots::open(&project, &state, &extras),
            Err(Error::Denied)
        ));
    }
    let r = WorkspaceRoots::open(&project, &state, &[&backup]).unwrap();
    let old = p.join("former");
    fs::rename(&backup, &old).unwrap();
    assert_eq!(r.verify(), Err(Error::Conflict));
    fs::rename(old, &backup).unwrap();
    assert_eq!(r.verify(), Err(Error::Conflict));
    let fresh = WorkspaceRoots::open(&project, &state, &[&backup]).unwrap();
    let lease = fresh.state_dir().unwrap();
    assert_eq!(
        lease.confirm(&File::open(backup).unwrap()),
        Err(Error::Conflict)
    );
    assert_eq!(fresh.verify(), Err(Error::Conflict));
}
#[test]
fn bounded_input_and_real_partial_failure() {
    let d = temporary();
    let p = d.path();
    let project = p.join("project");
    let state = p.join("state");
    fs::write(state.join("old.json"), "untouched").unwrap();
    assert!(matches!(
        WorkspaceRoots::open(&project, Path::new(""), &[]),
        Err(Error::Denied)
    ));
    for n in [4096, 4097] {
        assert!(matches!(
            WorkspaceRoots::open(&project, "x".repeat(n), &[]),
            Err(Error::Limit)
        ));
    }
    let target = p.join("first").join("x".repeat(300));
    let error = WorkspaceRoots::initialize(&project, target, &[&state])
        .err()
        .unwrap();
    assert_eq!(
        (error.reason, error.created, error.planned),
        (Error::Limit, 1, 2)
    );
    assert!(p.join("first").is_dir());
    assert_eq!(fs::read_dir(p.join("first")).unwrap().count(), 0);
    assert_eq!(
        fs::read_to_string(state.join("old.json")).unwrap(),
        "untouched"
    );
}

#[test]
fn d4_seven_retained_roots_are_allowed_but_eight_and_nested_are_rejected() {
    let d = temporary();
    let p = d.path();
    let paths: Vec<_> = (0..8)
        .map(|i| {
            let child = p.join(format!("old{i}"));
            fs::create_dir(&child).unwrap();
            fs::set_permissions(&child, Permissions::from_mode(0o700)).unwrap();
            child
        })
        .collect();
    let old: Vec<_> = paths.iter().map(|s| s.as_path()).collect();
    let open = |old: &[&Path]| WorkspaceRoots::open(p.join("project"), p.join("state"), old);
    let r = open(&old[..7]).unwrap();
    let lease = r.state_dir().unwrap();
    assert_eq!(
        lease.confirm(&File::open(p.join("retired")).unwrap()),
        Err(Error::Conflict)
    );
    assert_eq!(r.verify(), Err(Error::Conflict));
    assert!(matches!(open(&old), Err(Error::Limit)));
    let nested = p.join("project/history");
    fs::create_dir(&nested).unwrap();
    fs::set_permissions(&nested, Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(open(&[&nested]), Err(Error::Denied)));
    let alias = p.join("sym");
    std::os::unix::fs::symlink(&paths[0], &alias).unwrap();
    assert!(matches!(open(&[&alias]), Err(Error::Denied)));
}
