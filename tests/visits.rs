use loushang::{
    hosting::{Cancellation, Error, discovery::Query},
    local::Registration,
    production::coding::project::Project,
};
use std::{cell::Cell, fs, os::unix::fs::DirBuilderExt, path::Path};

fn fixture() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    for p in ["shop", "other/shop", "state", "old"] {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(home.path().join(p))
            .unwrap();
    }
    fs::write(home.path().join("state/history"), "keep").unwrap();
    home
}

fn open(home: &Path, folder: &str) -> Registration {
    Registration::open(
        &home.join(folder),
        &home.join("state"),
        &[&home.join("old")],
    )
    .unwrap()
}

#[test]
fn the_same_name_and_the_previous_visit_grant_nothing() {
    let home = fixture();
    let mut left = open(home.path(), "shop");
    let right = open(home.path(), "other/shop");
    let first = left.visit();
    assert_ne!(first.project(), right.visit().project());
    assert_eq!(left.close(right.visit()), Err(Error::Conflict));
    assert_eq!(left.reopen(first), Err(Error::Busy));
    left.close(first).unwrap();
    left.close(first).unwrap();
    let closed: Result<(), Error> = left.with_roots(first, || true, |_| panic!("already closed"));
    assert_eq!(closed, Err(Error::Conflict));
    let next = left.reopen(first).unwrap();
    assert_ne!(first, next);
    assert_eq!(first.project(), next.project());
    for stale in [first, right.visit()] {
        assert_eq!(
            left.with_roots(stale, || true, |_| Ok(())),
            Err(Error::Conflict)
        );
        assert_eq!(left.close(stale), Err(Error::Conflict));
    }
    left.with_roots(next, || true, |roots| roots.verify())
        .unwrap();
    left.close(next).unwrap();
    assert_eq!(
        fs::read(home.path().join("state/history")).unwrap(),
        b"keep"
    );
}

#[test]
fn both_active_and_retained_private_data_are_out_of_bounds() {
    let home = fixture();
    let root = home.path();
    let state = root.join("state");
    let old = root.join("old");
    for (active, retained) in [(&old, &state), (&state, &old)] {
        assert!(Registration::open(retained, active, &[retained]).is_err());
        assert!(Registration::open(active, active, &[retained]).is_err());
    }
    assert!(Registration::open(Path::new("shop"), &state, &[&old]).is_err());
    assert!(Registration::open(&root.join("shop"), &root.join("missing"), &[]).is_err());
    assert!(!root.join("missing").exists());
}

#[test]
fn no_access_before_permission_and_no_result_after_loss() {
    let home = fixture();
    let mut registration = open(home.path(), "shop");
    let visit = registration.visit();
    let approved = Cell::new(false);
    let never: Result<(), Error> =
        registration.with_roots(visit, || false, |_| panic!("unexpected read"));
    assert_eq!(never, Err(Error::Denied));
    for reply in [Ok("private"), Err(Error::Limit)] {
        approved.set(true);
        let observed = registration.with_roots(
            visit,
            || approved.get(),
            |_| {
                approved.set(false);
                reply
            },
        );
        assert_eq!(observed, Err(Error::Denied));
    }
}

#[test]
fn retiring_an_active_consumer_closes_access_until_every_handle_returns() {
    let home = fixture();
    let mut registration = open(home.path(), "shop");
    let visit = registration.visit();
    let task = registration
        .with_roots(visit, || true, |roots| Project::open(roots, "解释总额"))
        .unwrap();
    assert_eq!(registration.close(visit), Err(Error::Busy));
    assert!(task.analysis(".", &["rs"]).is_err());
    assert_eq!(registration.reopen(visit), Err(Error::Busy));
    assert!(registration.with_roots(visit, || true, |_| Ok(())).is_err());
    drop(task);
    registration.close(visit).unwrap();
    registration.reopen(visit).unwrap();
}

#[test]
fn a_replacement_does_not_become_the_registered_folder() {
    let home = fixture();
    let root = home.path();
    let mut registration = open(root, "shop");
    let visit = registration.visit();
    let replace = || {
        fs::rename(root.join("shop"), root.join("prior")).unwrap();
        fs::create_dir(root.join("shop")).unwrap();
    };
    let result = registration.with_roots(
        visit,
        || true,
        |_| {
            replace();
            Ok("from prior")
        },
    );
    assert_eq!(result, Err(Error::Conflict));
    registration.close(visit).unwrap();
    assert_eq!(registration.reopen(visit), Err(Error::Conflict));
}

#[test]
fn dropping_the_owner_revokes_its_live_readers() {
    let home = fixture();
    let mut registration = open(home.path(), "shop");
    let visit = registration.visit();
    let reader = registration
        .with_roots(visit, || true, |root| root.discovery(".", &["rs"]))
        .unwrap();
    let stop = Cancellation::new();
    reader.inspect(Query::List, &stop).unwrap();
    drop(registration);
    assert!(reader.inspect(Query::List, &stop).is_err());
}

#[test]
fn a_private_subtree_is_never_part_of_the_selected_project() {
    let home = fixture();
    let root = home.path();
    let shop = root.join("shop");
    let nested = shop.join("private");
    fs::DirBuilder::new().mode(0o700).create(&nested).unwrap();
    fs::write(nested.join("data.rs"), "never an input").unwrap();
    let outer = root.join("state");
    assert!(Registration::open(&shop, &nested, &[]).is_err());
    assert!(Registration::open(&shop, &outer, &[&nested]).is_err());
    assert_eq!(fs::read(nested.join("data.rs")).unwrap(), b"never an input");
}

#[test]
fn replacing_a_retained_root_blocks_reopen_without_rebinding_any_data() {
    let home = fixture();
    let root = home.path();
    let mut registration = open(root, "shop");
    let visit = registration.visit();
    registration.close(visit).unwrap();
    fs::rename(root.join("old"), root.join("prior")).unwrap();
    fs::DirBuilder::new()
        .mode(0o700)
        .create(root.join("old"))
        .unwrap();
    assert_eq!(registration.reopen(visit), Err(Error::Conflict));
    assert_eq!(registration.visit(), visit);
    assert_eq!(fs::read(root.join("state/history")).unwrap(), b"keep");
    fs::rename(root.join("old"), root.join("unused")).unwrap();
    fs::rename(root.join("prior"), root.join("old")).unwrap();
    let renewed = registration.reopen(visit).unwrap();
    assert_ne!(visit, renewed);
    registration.close(renewed).unwrap();
}

#[test]
fn a_complete_protection_list_cannot_be_silently_truncated() {
    let home = fixture();
    let project = home.path().join("shop");
    let state = home.path().join("state");
    let preserved: Vec<_> = (0..8)
        .map(|n| home.path().join(format!("past-{n}")))
        .collect();
    let mut roots = Vec::new();
    for p in &preserved {
        fs::DirBuilder::new().mode(0o700).create(p).unwrap();
        roots.push(p.as_path());
    }
    let mut max = Registration::open(&project, &state, &roots[..7]).unwrap();
    let last = max.visit();
    max.close(last).unwrap();
    assert!(matches!(
        Registration::open(&project, &state, &roots),
        Err(Error::Limit)
    ));
}
