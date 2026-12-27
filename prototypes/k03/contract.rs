use loushang::harness::plugins::{
    author::Pin,
    local::{
        Action::{Install, Repair, Update},
        Error, Refusal, Store,
    },
};
use std::{env, fs, path::PathBuf, process::Command};

const ORIGINAL: &[u8] = include_bytes!("../data/resources/review.bundle");

fn pin() -> Pin {
    Pin {
        id: "review".into(),
        release: 2,
        sha256: "635c7e2ef730f00b5be2a08379d2f55849201b08ae150b5e600bb30db8762d0f".into(),
    }
}

fn newer() -> (Pin, Vec<u8>) {
    let bytes = std::str::from_utf8(ORIGINAL)
        .unwrap()
        .replace("\"release\":2", "\"release\":3")
        .into_bytes();
    (
        Pin {
            release: 3,
            sha256: "9de44152765f30907ceecd89c69bde19086d562a8af695abb26c24fffef7cdbc".into(),
            ..pin()
        },
        bytes,
    )
}

fn directory(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = env::current_dir()
        .unwrap()
        .join(format!("{name}-{}-{unique}", std::process::id()));
    fs::create_dir(&path).unwrap();
    path
}

fn installed(name: &str) -> (PathBuf, Store) {
    let path = directory(name);
    let mut store = Store::create(&path, "desk", "reader").unwrap();
    let old = store
        .apply("add", Install, 0, "press", &pin(), ORIGINAL)
        .unwrap();
    assert_eq!(old.outcome, Ok(1));
    assert_eq!(old.sha256, pin().sha256);
    (path, store)
}

#[test]
fn independent_record() {
    let root = directory("local");
    let source = directory("inbox").join("bundle");
    fs::write(&source, ORIGINAL).unwrap();
    let mut store = Store::create(&root, "desk", "reader").unwrap();
    let old = store
        .apply(
            "add",
            Install,
            0,
            "press",
            &pin(),
            &fs::read(&source).unwrap(),
        )
        .unwrap();
    assert_eq!(old.outcome, Ok(1));
    drop(store);
    fs::write(&source, newer().1).unwrap();
    let reopened = Store::open(&root, "desk", "reader").unwrap();
    assert_eq!(reopened.lookup("add").unwrap(), Some(old));
    assert_eq!(reopened.read("add").unwrap().bytes(), ORIGINAL);
    fs::remove_file(&source).unwrap();
    assert_eq!(reopened.read("add").unwrap().bytes(), ORIGINAL);
}

#[test]
fn no_cross_scope_or_implicit_creation() {
    let (root, store) = installed("primary");
    assert!(matches!(
        Store::open(&root, "desk", "reader"),
        Err(Error::Busy)
    ));
    drop(store);
    assert!(matches!(
        Store::create(&root, "desk", "reader"),
        Err(Error::Conflict)
    ));
    for (p, w) in [("other", "reader"), ("desk", "writer")] {
        assert!(matches!(Store::open(&root, p, w), Err(Error::Scope)));
        let path = directory(w);
        assert!(matches!(Store::open(&path, p, w), Err(Error::Unavailable)));
        let mut other = Store::create(&path, p, w).unwrap();
        assert_eq!(other.lookup("add").unwrap(), None);
        assert_eq!(other.selected("review").unwrap(), None);
        let (want, bytes) = newer();
        let added = other
            .apply("add", Install, 0, "press", &want, &bytes)
            .unwrap();
        assert_eq!(added.outcome, Ok(1));
        assert_eq!(added.product, p);
        assert_eq!(added.workspace, w);
        assert_eq!(other.read("add").unwrap().bytes(), bytes);
    }
    assert_eq!(
        Store::open(&root, "desk", "reader")
            .unwrap()
            .read("add")
            .unwrap()
            .bytes(),
        ORIGINAL
    );
}

#[test]
fn check_separate_pin_on_every_write() {
    let path = directory("replace");
    let mut s = Store::create(&path, "desk", "reader").unwrap();
    let (next, v3) = newer();
    let changed = [ORIGINAL, b" "].concat();
    for (id, action, rev, want, bytes) in [
        ("first", Install, 0, pin(), changed.clone()),
        ("heal", Repair, 1, pin(), changed),
        ("new", Update, 1, next, [v3.as_slice(), b" "].concat()),
    ] {
        let missing = Pin {
            id: want.id.clone(),
            release: want.release,
            sha256: String::new(),
        };
        assert_eq!(
            s.apply(id, action, rev, "press", &missing, &bytes),
            Err(Error::Invalid)
        );
        assert_eq!(
            s.confirm(id, action, rev, "press", &missing, &bytes),
            Err(Error::Invalid)
        );
        assert_eq!(s.lookup(id).unwrap(), None);
        let receipt = s.apply(id, action, rev, "press", &want, &bytes).unwrap();
        assert_eq!(
            receipt.outcome,
            Err(Refusal::Package {
                at: "pin.sha256".into()
            })
        );
        assert_ne!(receipt.observed, receipt.sha256);
        assert_eq!(
            s.confirm(id, action, rev, "press", &want, &bytes).unwrap(),
            Some(receipt)
        );
        assert_eq!(s.revision().unwrap(), rev);
        assert!(matches!(s.read(id), Err(Error::NoCommit)));
        if rev == 0 {
            assert_eq!(s.selected("review").unwrap(), None);
            assert_eq!(
                s.apply("add", Install, 0, "press", &pin(), ORIGINAL)
                    .unwrap()
                    .outcome,
                Ok(1)
            );
        }
        assert_eq!(s.selected("review").unwrap().unwrap().operation, "add");
        assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    }
}

#[test]
fn compare_and_repeat() {
    let (root, mut s) = installed("ops");
    let (next, v3) = newer();
    let old = s.lookup("add").unwrap().unwrap();
    let rejected = s.apply("stale", Update, 0, "press", &next, &v3).unwrap();
    assert_eq!(rejected.outcome, Err(Refusal::Stale));
    assert_eq!(
        s.apply("send", Update, 1, "press", &next, &v3)
            .unwrap()
            .outcome,
        Ok(2)
    );
    drop(s);
    let mut s = Store::open(&root, "desk", "reader").unwrap();
    assert_eq!(
        s.confirm("stale", Update, 0, "press", &next, &v3)
            .unwrap()
            .as_ref(),
        Some(&rejected)
    );
    assert_eq!(
        s.confirm("add", Install, 0, "press", &pin(), ORIGINAL)
            .unwrap()
            .as_ref(),
        Some(&old)
    );
    assert_eq!(
        s.apply("stale", Update, 0, "press", &next, &v3).unwrap(),
        rejected
    );
    assert_eq!(
        s.apply("add", Install, 0, "press", &pin(), ORIGINAL)
            .unwrap(),
        old
    );
    for (action, expected, source, want, bytes) in [
        (Update, 0, "press", pin(), ORIGINAL),
        (Install, 1, "press", pin(), ORIGINAL),
        (Install, 0, "new", pin(), ORIGINAL),
        (
            Install,
            0,
            "press",
            Pin {
                id: "renamed".into(),
                ..pin()
            },
            ORIGINAL,
        ),
        (
            Install,
            0,
            "press",
            Pin {
                release: 3,
                ..pin()
            },
            ORIGINAL,
        ),
        (
            Install,
            0,
            "press",
            Pin {
                sha256: next.sha256.clone(),
                ..pin()
            },
            ORIGINAL,
        ),
        (Install, 0, "press", next, ORIGINAL),
        (Install, 0, "press", pin(), &v3),
    ] {
        assert_eq!(
            s.confirm("add", action, expected, source, &want, bytes),
            Err(Error::Conflict)
        );
        assert_eq!(
            s.apply("add", action, expected, source, &want, bytes),
            Err(Error::Conflict)
        );
    }
    assert_eq!(
        s.apply("stale", Update, 2, "press", &pin(), ORIGINAL),
        Err(Error::Conflict)
    );
    assert_eq!(s.revision().unwrap(), 2);
    assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    assert_eq!(s.read("send").unwrap().bytes(), v3);
    assert_eq!(s.selected("review").unwrap().unwrap().operation, "send");
}

#[test]
fn deliberate_transitions() {
    let (_, mut s) = installed("actions");
    let (next, v3) = newer();
    let altered = Pin {
        sha256: "1c4b03ab50e2e747c50ddba9e881c6a8264b3285d9349667c544cd1b161da9c5".into(),
        ..pin()
    };
    let bytes = [ORIGINAL, b" "].concat();
    for (id, action, source, want, input, why) in [
        (
            "again",
            Install,
            "press",
            &next,
            v3.as_slice(),
            Refusal::AlreadyInstalled,
        ),
        ("swap", Update, "other", &next, &v3, Refusal::WrongSource),
        (
            "replace",
            Repair,
            "press",
            &next,
            &v3,
            Refusal::WrongRevision,
        ),
        (
            "drift",
            Repair,
            "press",
            &altered,
            &bytes,
            Refusal::WrongRevision,
        ),
        (
            "same",
            Update,
            "press",
            &altered,
            &bytes,
            Refusal::WrongRevision,
        ),
    ] {
        assert_eq!(
            s.apply(id, action, 1, source, want, input).unwrap().outcome,
            Err(why)
        );
    }
    assert_eq!(
        s.apply("go", Update, 1, "press", &next, &v3)
            .unwrap()
            .outcome,
        Ok(2)
    );
    assert_eq!(
        s.apply("back", Update, 2, "press", &pin(), ORIGINAL)
            .unwrap()
            .outcome,
        Err(Refusal::WrongRevision)
    );
    assert_eq!(s.read("go").unwrap().bytes(), v3);
}

#[test]
fn interrupted_update() {
    let (next, v3) = newer();
    if let Some(root) = env::var_os("K03_TEST_ROOT") {
        let mut s = Store::open(&PathBuf::from(root), "desk", "reader").unwrap();
        let _ = s.apply("change", Update, 1, "press", &next, &v3).unwrap();
        panic!("未触发演练断点");
    }
    let (root, store) = installed("interrupt");
    drop(store);
    for point in ["staged", "committed"] {
        let status = Command::new(env::current_exe().unwrap())
            .args(["--exact", "interrupted_update"])
            .env("K03_TEST_ROOT", &root)
            .env("K03_FIXTURE_EXIT", point)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(86));
        let mut s = Store::open(&root, "desk", "reader").unwrap();
        let observed = s.confirm("change", Update, 1, "press", &next, &v3).unwrap();
        assert_eq!(observed, s.lookup("change").unwrap());
        if point == "staged" {
            assert_eq!(observed, None);
            assert_eq!(s.revision().unwrap(), 1);
            assert_eq!(s.selected("review").unwrap().unwrap().operation, "add");
        } else {
            let committed = observed.unwrap();
            assert_eq!(committed.outcome, Ok(2));
            assert_eq!(
                s.apply("change", Update, 1, "press", &next, &v3).unwrap(),
                committed
            );
            assert_eq!(s.revision().unwrap(), 2);
            assert_eq!(s.read("change").unwrap().bytes(), v3);
        }
        assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    }
}

#[test]
fn two_plugins_one_inventory() {
    let (_, mut s) = installed("two");
    let second = Pin {
        id: "second".into(),
        sha256: "082ae7c469ea0bbe406f8526bc62008784882f35f870ee995b509d9e17455d42".into(),
        ..pin()
    };
    let bytes = std::str::from_utf8(ORIGINAL)
        .unwrap()
        .replace("\"review\"", "\"second\"")
        .into_bytes();
    let early = s
        .apply("early", Repair, 1, "press", &second, &bytes)
        .unwrap();
    assert_eq!(early.outcome, Err(Refusal::Missing));
    assert_eq!(
        s.apply("two", Install, 1, "press", &second, &bytes)
            .unwrap()
            .outcome,
        Ok(2)
    );
    assert_eq!(
        s.apply("early", Repair, 1, "press", &second, &bytes)
            .unwrap(),
        early
    );
    assert_eq!(
        s.apply("one", Repair, 1, "press", &pin(), ORIGINAL)
            .unwrap()
            .outcome,
        Err(Refusal::Stale)
    );
    assert_eq!(s.selected("second").unwrap().unwrap().operation, "two");
    assert_eq!(s.selected("review").unwrap().unwrap().operation, "add");
}

#[test]
fn invalid_envelopes_do_not_reserve_a_number() {
    let (_, mut s) = installed("limit");
    let missing = Pin {
        sha256: String::new(),
        ..pin()
    };
    assert_eq!(
        s.apply("retry", Repair, 1, "press", &missing, ORIGINAL),
        Err(Error::Invalid)
    );
    assert_eq!(
        s.apply("retry", Repair, 1, "press", &pin(), &vec![0; 65537]),
        Err(Error::Invalid)
    );
    assert_eq!(
        s.apply("retry", Repair, 1, "../private", &pin(), ORIGINAL),
        Err(Error::Invalid)
    );
    assert_eq!(s.lookup("retry").unwrap(), None);
    assert_eq!(
        s.apply("retry", Repair, 1, "press", &pin(), ORIGINAL)
            .unwrap()
            .outcome,
        Ok(2)
    );
    assert_eq!(s.selected("review").unwrap().unwrap().operation, "retry");
}

// 仅此项注入夹具故障。损坏内容可按原身份修复，损坏管理记录不能靠外来包重建。
#[test]
fn repair_does_not_trust_broken_content() {
    let (root, mut s) = installed("repair");
    fs::write(root.join("package-1"), newer().1).unwrap();
    assert!(matches!(s.read("add"), Err(Error::Damaged)));
    let fix = s
        .apply("fix", Repair, 1, "press", &pin(), ORIGINAL)
        .unwrap();
    assert_eq!(fix.outcome, Ok(2));
    drop(s);
    let s = Store::open(&root, "desk", "reader").unwrap();
    assert_eq!(s.lookup("fix").unwrap(), Some(fix));
    assert_eq!(s.selected("review").unwrap().unwrap().operation, "fix");
    assert_eq!(s.read("fix").unwrap().bytes(), ORIGINAL);
    assert!(matches!(s.read("add"), Err(Error::Damaged)));
    fs::remove_file(root.join("package-2")).unwrap();
    assert!(matches!(s.read("fix"), Err(Error::Unavailable)));
    assert_eq!(s.lookup("fix").unwrap().unwrap().outcome, Ok(2));
    fs::write(root.join("index"), b"incomplete").unwrap();
    assert_eq!(s.lookup("fix"), Err(Error::Damaged));
    drop(s);
    assert!(matches!(
        Store::open(&root, "desk", "reader"),
        Err(Error::Damaged)
    ));
}

#[test]
fn full_book_still_answers_existing_operations() {
    let (_, mut s) = installed("full");
    let first = s.lookup("add").unwrap().unwrap();
    for i in 1..128 {
        assert_eq!(
            s.apply(&format!("old-{i}"), Install, 0, "press", &pin(), ORIGINAL)
                .unwrap()
                .outcome,
            Err(Refusal::Stale)
        );
    }
    assert_eq!(
        s.apply("more", Repair, 1, "press", &pin(), ORIGINAL),
        Err(Error::Full)
    );
    assert_eq!(
        s.apply("add", Install, 0, "press", &pin(), ORIGINAL)
            .unwrap(),
        first
    );
    assert_eq!(s.lookup("more").unwrap(), None);
    assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    assert_eq!(s.revision().unwrap(), 1);
}

// 发送端失联，恢复端只有事先另存的意图、独立 Pin 和确切原件。
#[test]
fn lost_conflict() {
    let (next, v3) = newer();
    let changed = [ORIGINAL, b" "].concat();
    if let Some(root) = env::var_os("K03_CONFLICT_ROOT") {
        let mut s = Store::open(&PathBuf::from(root), "desk", "reader").unwrap();
        let result = if env::var_os("K03_ALTERED").is_some() {
            s.apply("add", Install, 0, "press", &pin(), &changed)
        } else {
            s.apply("add", Update, 1, "press", &next, &v3)
        };
        assert_eq!(result, Err(Error::Conflict));
        std::process::exit(87);
    }
    let (root, store) = installed("lost");
    let original = store.lookup("add").unwrap().unwrap();
    drop(store);
    for (action, rev, want, bytes) in [(Update, 1, next, v3), (Install, 0, pin(), changed)] {
        let mut child = Command::new(env::current_exe().unwrap());
        child
            .args(["--exact", "lost_conflict"])
            .env("K03_CONFLICT_ROOT", &root)
            .env_remove("K03_ALTERED");
        if action == Install {
            child.env("K03_ALTERED", "1");
        }
        assert_eq!(child.status().unwrap().code(), Some(87));
        let s = Store::open(&root, "desk", "reader").unwrap();
        assert_eq!(
            s.confirm("add", action, rev, "press", &want, &bytes),
            Err(Error::Conflict)
        );
        assert_eq!(s.lookup("add").unwrap().as_ref(), Some(&original));
        assert_eq!(s.selected("review").unwrap().as_ref(), Some(&original));
        assert_eq!(s.revision().unwrap(), 1);
        assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    }
}
