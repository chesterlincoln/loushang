use loushang::harness::plugins::{
    author::Pin,
    local::{
        Action::{Install, Repair, Update},
        Error, Refusal, Store,
    },
};
use std::{
    env, fs,
    os::unix::{fs::DirBuilderExt, process::ExitStatusExt},
    path::{Path, PathBuf},
    process::Command,
};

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

struct PrivateDir(PathBuf);
impl std::ops::Deref for PrivateDir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}
impl Drop for PrivateDir {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn directory(name: &str) -> PrivateDir {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = env::temp_dir().join(format!("{name}-{}-{unique}", std::process::id()));
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    PrivateDir(path)
}

fn installed(name: &str) -> (PrivateDir, Store) {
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
    let inbox = directory("inbox");
    let source = inbox.join("bundle");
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
    let (_root, mut s) = installed("actions");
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

// 只向子进程本次更新注入故障。调用顺序为重开目录、原件、目录、索引、目录。
#[test]
#[ignore = "需 Linux strace，独立脚本和实施验收包含此测试"]
fn interrupted_update() {
    let (next, v3) = newer();
    if let Ok(point) = env::var("K03_TEST_POINT") {
        let mut s = Store::open(&env::current_dir().unwrap(), "desk", "reader").unwrap();
        let result = s.apply("change", Update, 1, "press", &next, &v3);
        if point == "space" {
            assert_eq!(result, Err(Error::Full));
            assert_eq!(s.lookup("change").unwrap(), None);
        } else {
            assert_eq!(point, "uncertain");
            assert_eq!(result, Err(Error::Uncertain));
            assert_eq!(
                s.confirm("change", Update, 1, "press", &next, &v3),
                Err(Error::Uncertain)
            );
            assert_eq!(
                s.apply("another", Repair, 1, "press", &pin(), ORIGINAL),
                Err(Error::Uncertain)
            );
        }
        return;
    }
    for (point, fault) in [
        ("space", "error=ENOSPC:when=4"),
        ("staged", "signal=SIGKILL:when=3"),
        ("committed", "signal=SIGKILL:when=5"),
        ("uncertain", "error=EIO:when=5"),
    ] {
        let (root, store) = installed(point);
        drop(store);
        let status = Command::new("strace")
            .args(["-f", "-qq", "-o", "/dev/null", "-e"])
            .arg(format!("inject=fsync:{fault}"))
            .arg(env::current_exe().unwrap())
            .args(["--exact", "--ignored", "interrupted_update"])
            .current_dir(&*root)
            .env("K03_TEST_POINT", point)
            .status()
            .unwrap();
        if fault.starts_with("signal=") {
            assert_eq!(status.signal(), Some(9));
        } else {
            assert!(status.success());
        }
        let mut s = Store::open(&root, "desk", "reader").unwrap();
        let observed = s.confirm("change", Update, 1, "press", &next, &v3).unwrap();
        assert_eq!(observed, s.lookup("change").unwrap());
        if matches!(point, "staged" | "space") {
            assert_eq!(observed, None);
            assert_eq!(s.revision().unwrap(), 1);
            assert_eq!(s.selected("review").unwrap().unwrap().operation, "add");
        } else {
            assert_eq!(observed.as_ref().unwrap().outcome, Ok(2));
        }
        let result = s.apply("change", Update, 1, "press", &next, &v3).unwrap();
        assert_eq!(result.outcome, Ok(2));
        if let Some(committed) = observed {
            assert_eq!(result, committed);
        }
        assert_eq!(s.revision().unwrap(), 2);
        assert_eq!(s.lookup("another").unwrap(), None);
        assert_eq!(s.read("change").unwrap().bytes(), v3);
        assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    }
}

#[test]
fn two_plugins_one_inventory() {
    let (_root, mut s) = installed("two");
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
    let (_root, mut s) = installed("limit");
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

// 主动损坏独占测试库。损坏内容可按原身份修复，损坏管理记录不能靠外来包重建。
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
    let (_root, mut s) = installed("full");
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
            .env("K03_CONFLICT_ROOT", &*root)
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

#[test]
fn private_root_and_exclusive_owner() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    if let Some(path) = env::var_os("K03_BUSY_ROOT") {
        assert_eq!(
            Store::open(&PathBuf::from(path), "desk", "reader").err(),
            Some(Error::Busy)
        );
        return;
    }
    let (root, store) = installed("exclusive");
    let status = Command::new(env::current_exe().unwrap())
        .args(["--exact", "private_root_and_exclusive_owner"])
        .env("K03_BUSY_ROOT", &*root)
        .status()
        .unwrap();
    assert!(status.success());
    drop(store);

    let alias = directory("alias");
    let link = alias.join("elsewhere");
    symlink(&*root, &link).unwrap();
    assert!(Store::open(&link, "desk", "reader").is_err());
    fs::set_permissions(&*root, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        Store::open(&root, "desk", "reader").err(),
        Some(Error::Invalid)
    );
    fs::set_permissions(&*root, fs::Permissions::from_mode(0o700)).unwrap();
    fs::hard_link(root.join("index"), alias.join("shared")).unwrap();
    assert_eq!(
        Store::open(&root, "desk", "reader").err(),
        Some(Error::Damaged)
    );
    fs::remove_file(alias.join("shared")).unwrap();
    assert_eq!(
        Store::open(&root, "desk", "reader")
            .unwrap()
            .revision()
            .unwrap(),
        1
    );
}

// 只在新子进程设置掩码，避免并发测试互相改变进程状态。
fn masked_writer(root: &Path, action: &str, fault: Option<&str>) {
    let mut child = Command::new("sh");
    // 模拟设置权限未生效时保留可读位。仅核对内容，无法发现缺少属主写位。
    let mask = if fault == Some("retval=0:when=2") {
        "0277"
    } else {
        "0477"
    };
    child.args(["-c", r#"umask "$1"; shift; exec "$@""#, "writer", mask]);
    if let Some(fault) = fault {
        child
            .args(["strace", "-f", "-qq", "-o", "/dev/null", "-e"])
            .arg(format!("inject=fchmod:{fault}"));
    }
    let status = child
        .arg(env::current_exe().unwrap())
        .args(["--exact", "publish_under_restrictive_mask"])
        .env("K03_MASK_ACTION", action)
        .current_dir(root)
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
fn publish_under_restrictive_mask() {
    use std::os::unix::fs::MetadataExt;
    let (next, v3) = newer();
    if let Ok(action) = env::var("K03_MASK_ACTION") {
        let root = env::current_dir().unwrap();
        if action == "create" {
            let mut s = Store::create(&root, "desk", "reader").unwrap();
            assert_eq!(
                s.apply("add", Install, 0, "press", &pin(), ORIGINAL)
                    .unwrap()
                    .outcome,
                Ok(1)
            );
            return;
        }
        let mut s = Store::open(&root, "desk", "reader").unwrap();
        if action == "reject" {
            assert_eq!(
                s.apply("bad", Update, 1, "press", &next, b"{")
                    .unwrap()
                    .outcome,
                Err(Refusal::Package { at: "$".into() })
            );
            return;
        }
        let result = s.apply("go", Update, 1, "press", &next, &v3);
        if action == "fail" {
            assert_eq!(result, Err(Error::Unavailable));
        } else {
            assert_eq!(result.unwrap().outcome, Ok(2));
        }
        return;
    }
    let fresh = directory("fresh");
    masked_writer(&fresh, "create", None);
    assert_eq!(
        Store::open(&fresh, "desk", "reader")
            .unwrap()
            .read("add")
            .unwrap()
            .bytes(),
        ORIGINAL
    );
    let (root, s) = installed("mask");
    drop(s);
    masked_writer(&root, "reject", None);
    masked_writer(&root, "update", None);
    for file in ["index", "package-1", "package-2"] {
        assert_eq!(
            fs::metadata(root.join(file)).unwrap().mode() & 0o7777,
            0o600
        );
    }
    let s = Store::open(&root, "desk", "reader").unwrap();
    assert_eq!(
        s.confirm("add", Install, 0, "press", &pin(), ORIGINAL)
            .unwrap()
            .unwrap()
            .outcome,
        Ok(1)
    );
    assert_eq!(
        s.confirm("go", Update, 1, "press", &next, &v3)
            .unwrap()
            .unwrap()
            .outcome,
        Ok(2)
    );
    assert_eq!(
        s.confirm("bad", Update, 1, "press", &next, b"{")
            .unwrap()
            .unwrap()
            .outcome,
        Err(Refusal::Package { at: "$".into() })
    );
    assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    assert_eq!(s.read("go").unwrap().bytes(), v3);
}

#[test]
#[ignore = "需 strace 注入暂存文件描述符权限故障"]
fn permission_failure_keeps_previous_index() {
    let (root, s) = installed("preserve");
    let original = fs::read(root.join("index")).unwrap();
    drop(s);
    for fault in [
        "error=EPERM:when=1",
        "error=EPERM:when=2",
        "retval=0:when=2",
    ] {
        masked_writer(&root, "fail", Some(fault));
        assert_eq!(fs::read(root.join("index")).unwrap(), original);
        assert!(!root.join("pending").exists());
        let s = Store::open(&root, "desk", "reader").unwrap();
        assert_eq!(s.lookup("go").unwrap(), None);
        assert_eq!(s.revision().unwrap(), 1);
        assert_eq!(s.selected("review").unwrap().unwrap().operation, "add");
        assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
    }
    masked_writer(&root, "update", None);
    assert_eq!(
        Store::open(&root, "desk", "reader")
            .unwrap()
            .read("go")
            .unwrap()
            .bytes(),
        newer().1
    );
}

#[test]
fn rejected_json_positions_survive_reopen() {
    let (root, mut s) = installed("position");
    let (next, _) = newer();
    let bad = b"{\n\"bundle_version\":\"bad\"}";
    let row = s.apply("type", Update, 1, "press", &next, bad).unwrap();
    let Err(Refusal::Package { at }) = &row.outcome else {
        panic!("应拒绝字段类型错误")
    };
    let (line, column) = at.split_once(':').unwrap();
    assert_eq!(line, "2");
    assert!(column.parse::<usize>().unwrap() > 0);
    drop(s);
    let s = Store::open(&root, "desk", "reader").unwrap();
    assert_eq!(
        s.confirm("type", Update, 1, "press", &next, bad).unwrap(),
        Some(row)
    );
    assert_eq!(s.read("add").unwrap().bytes(), ORIGINAL);
}
