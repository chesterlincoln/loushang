use loushang::hosting::{Cancellation, Effect, Error, Grant, Operation, Plan, Workspace};
use sha2::{Digest, Sha256};
use std::{fs, os::unix::fs::MetadataExt, path::Path};

fn project(root: &Path, target: &str, unit: bool) -> Workspace {
    let mut grants = vec![Grant {
        path: target.into(),
        writable: true,
    }];
    if unit {
        grants.push(Grant {
            path: "unit".into(),
            writable: false,
        });
    }
    Workspace::open_files(root, grants).unwrap()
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

fn approved(w: &Workspace, path: &str, value: &str) -> (Plan, Effect) {
    let before = w.read(path).unwrap();
    let plan = w.plan(proposal(path, value)).unwrap();
    assert_eq!(plan.operation(), &proposal(path, value));
    assert_eq!(plan.fingerprint(), w.fingerprint().unwrap());
    assert!(plan.preview().contains(&format!("-{before}")));
    assert!(plan.preview().contains(&format!("+{value}")));
    let receipt = Effect::Written {
        before: format!("{:x}", Sha256::digest(&before)),
        after: format!("{:x}", Sha256::digest(value)),
        diff: plan.preview().to_owned(),
    };
    (plan, receipt)
}

#[tokio::test]
async fn two_open_sessions_with_equal_or_distinct_targets() {
    for (other, reverse, unit) in [
        ("stock", false, true),
        ("stock", true, true),
        ("stock", false, false),
        ("stock", true, false),
        ("total", false, true),
    ] {
        let dir = folder();
        let root = dir.path();
        let mut one = project(root, "stock", true);
        let mut two = project(root, other, unit);
        let originals = ["stock", "total"].map(|p| fs::File::open(root.join(p)).unwrap());
        let (a, first) = approved(&one, "stock", "first");
        let (b, second) = approved(&two, other, "second");
        let stale = two.plan(proposal(other, "late")).unwrap();
        let c = Cancellation::new();
        // Control which future polls first. The contract does not favor a session.
        let (left, right) = if reverse {
            let (r, l) = tokio::join!(biased; two.execute(b,&c), one.execute(a,&c));
            (l, r)
        } else {
            tokio::join!(biased; one.execute(a,&c), two.execute(b,&c))
        };
        let stock = match (left, right) {
            (Ok(l), Ok(r)) if other == "total" => {
                assert_eq!((l, r), (first, second));
                assert_eq!(two.read("total").unwrap(), "second");
                "first"
            }
            (Ok(l), Err(Error::Conflict)) if other == "stock" => {
                assert_eq!(l, first);
                "first"
            }
            (Err(Error::Conflict), Ok(r)) if other == "stock" => {
                assert_eq!(r, second);
                "second"
            }
            results => panic!("unexpected save results {results:?}"),
        };
        assert_eq!(two.execute(stale, &c).await, Err(Error::Conflict));
        assert_eq!(fs::read_to_string(root.join("stock")).unwrap(), stock);
        let total = if other == "total" {
            "second"
        } else {
            "initial"
        };
        assert_eq!(fs::read_to_string(root.join("total")).unwrap(), total);
        assert_eq!(one.read("unit").unwrap(), "initial");
        for file in originals {
            file.try_lock().unwrap();
            file.unlock().unwrap();
        }
        assert_released(root);
        eprintln!("other={other}, reverse={reverse}, unit={unit}, stock={stock}");
    }
}

#[tokio::test]
async fn prior_editor_save_invalidates_both_proposals() {
    let dir = folder();
    let root = dir.path();
    let mut one = project(root, "stock", true);
    let mut two = project(root, "stock", true);
    let a = one.plan(proposal("stock", "first")).unwrap();
    let b = two.plan(proposal("stock", "second")).unwrap();
    fs::write(root.join("stock"), "human").unwrap();
    let c = Cancellation::new();
    assert_eq!(one.execute(a, &c).await, Err(Error::Conflict));
    assert_eq!(two.execute(b, &c).await, Err(Error::Conflict));
    assert_eq!(fs::read_to_string(root.join("stock")).unwrap(), "human");
    assert_released(root);
}

#[test]
fn fingerprint_retains_the_order_and_width_of_approved_fields() {
    let dir = folder();
    let w = project(dir.path(), "stock", true);
    let mut expected = Sha256::new();
    expected.update(w.identity().as_bytes());
    for path in ["stock", "unit"] {
        let m = dir.path().join(path).metadata().unwrap();
        expected.update(m.dev().to_be_bytes());
        expected.update(m.ino().to_be_bytes());
        expected.update(u64::from(m.mode()).to_be_bytes());
        expected.update(m.ctime().to_be_bytes());
        expected.update(m.ctime_nsec().to_be_bytes());
        expected.update(7_u64.to_be_bytes());
        expected.update(b"initial");
    }
    assert_eq!(
        w.fingerprint().unwrap(),
        format!("{:x}", expected.finalize())
    );
}

#[tokio::test]
async fn first_save_can_push_a_larger_read_set_one_byte_over_the_limit() {
    let dir = folder();
    let root = dir.path();
    let mut small = project(root, "stock", true);
    let mut grants = vec![Grant {
        path: "stock".into(),
        writable: true,
    }];
    // stock plus sixteen read-only inputs is exactly 4 MiB.
    for i in 0..16 {
        let path = format!("input{i}");
        let len = 256 * 1024 - if i == 0 { "initial".len() } else { 0 };
        fs::write(root.join(&path), vec![b'x'; len]).unwrap();
        grants.push(Grant {
            path,
            writable: false,
        });
    }
    let mut large = Workspace::open_files(root, grants).unwrap();
    let (first, receipt) = approved(&small, "stock", "increase");
    let second = large.plan(proposal("stock", "next")).unwrap();
    let c = Cancellation::new();
    assert_eq!(small.execute(first, &c).await, Ok(receipt));
    assert_eq!(large.execute(second, &c).await, Err(Error::Limit));
    assert_eq!(large.read("stock").unwrap(), "increase");
    assert_eq!(large.fingerprint(), Err(Error::Limit));
    for path in large.files().chain(["unit"]) {
        fs::File::open(root.join(path)).unwrap().try_lock().unwrap();
    }
    assert_eq!(fs::read_dir(root).unwrap().count(), 19);
}
