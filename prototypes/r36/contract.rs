use loushang::hosting::{Cancellation, Effect, Error, Grant, Operation, Workspace};
use std::{fs, path::Path};

fn project(root: &Path, target: &str) -> Workspace {
    Workspace::open_files(
        root,
        vec![
            Grant {
                path: target.into(),
                writable: true,
            },
            Grant {
                path: "unit".into(),
                writable: false,
            },
        ],
    )
    .unwrap()
}
fn proposal(name: &str, value: &str) -> Operation {
    Operation::Write {
        path: name.into(),
        text: value.into(),
    }
}
fn assert_released(root: &Path) {
    for name in ["stock", "total", "unit"] {
        fs::File::open(root.join(name)).unwrap().try_lock().unwrap();
    }
    assert_eq!(fs::read_dir(root).unwrap().count(), 3);
}
fn folder() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for name in ["stock", "total", "unit"] {
        fs::write(tmp.path().join(name), "initial").unwrap();
    }
    tmp
}

#[tokio::test]
async fn two_open_sessions_with_equal_or_distinct_targets() {
    for other in ["stock", "total"] {
        let dir = folder();
        let root = dir.path();
        let mut one = project(root, "stock");
        let mut two = project(root, other);
        let a = one.plan(proposal("stock", "first")).unwrap();
        let b = two.plan(proposal(other, "second")).unwrap();
        let c = Cancellation::new();
        let (first, second) = tokio::join!(biased;one.execute(a,&c),two.execute(b,&c));
        assert!(matches!(first, Ok(Effect::Written { .. })));
        if other == "stock" {
            assert_eq!(second, Err(Error::Conflict));
        } else {
            assert!(matches!(second, Ok(Effect::Written { .. })));
            assert_eq!(fs::read_to_string(root.join("total")).unwrap(), "second");
        }
        assert_eq!(fs::read_to_string(root.join("stock")).unwrap(), "first");
        assert_released(root);
    }
}

#[tokio::test]
async fn prior_editor_save_invalidates_both_proposals() {
    let dir = folder();
    let root = dir.path();
    let mut one = project(root, "stock");
    let mut two = project(root, "stock");
    let a = one.plan(proposal("stock", "first")).unwrap();
    let b = two.plan(proposal("stock", "second")).unwrap();
    fs::write(root.join("stock"), "human").unwrap();
    let c = Cancellation::new();
    assert_eq!(one.execute(a, &c).await, Err(Error::Conflict));
    assert_eq!(two.execute(b, &c).await, Err(Error::Conflict));
    assert_eq!(fs::read_to_string(root.join("stock")).unwrap(), "human");
    assert_released(root);
}
