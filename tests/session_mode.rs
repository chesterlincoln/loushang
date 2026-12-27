//! Only synthetic inputs and checkpoints cross these isolated test processes.
use loushang::harness::{
    Binding, Error, Session, SessionDirectory,
    inputs::{self, Change, Checkpoint, Lane, Request, Status},
};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    process::Command,
};

fn binding() -> Binding {
    Binding {
        session: "books".into(),
        product: "desk".into(),
        workspace: "one".into(),
        model: "offline".into(),
    }
}

fn request() -> Request {
    Request {
        id: "unit".into(),
        operator: "host".into(),
        change: Change::Submit {
            lane: Lane::Steering,
            text: "带单位".into(),
            configuration: "one".into(),
        },
    }
}

fn fresh() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("session-mode-")
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn files(root: &Path, expected: usize) {
    let owner = root.metadata().unwrap().uid();
    let mut count = 0;
    for entry in fs::read_dir(root).unwrap() {
        let file = entry.unwrap();
        let m = file.metadata().unwrap();
        eprintln!("{:?} {:04o}", file.file_name(), m.mode() & 0o7777);
        assert!(m.is_file() && m.nlink() == 1);
        assert_eq!(m.uid(), owner);
        assert_eq!(m.mode() & 0o7777, 0o600);
        count += 1;
    }
    assert_eq!(count, expected);
}

fn admit(root: &Path, source: &SessionDirectory) {
    let mut first = None;
    let mut q = inputs::create_first_with_inputs(
        source,
        &binding(),
        "start",
        "盘点",
        |_| true,
        |mark| {
            files(root, 2);
            assert!(root.join("books.inputs").is_file());
            first = Some(mark.clone());
            Ok(())
        },
    )
    .unwrap();
    assert!(first.as_ref() == Some(q.checkpoint()));
    files(root, 3);
    assert!(q.change(request()).unwrap().fresh);
    files(root, 3);
    println!("saved {}", encode(q.checkpoint()));
}

fn encode(mark: &Checkpoint) -> String {
    serde_json::to_string(&(&mark.identity, mark.position, mark.digest)).unwrap()
}

fn decode(data: &str) -> Checkpoint {
    let (identity, position, digest) = serde_json::from_str(data).unwrap();
    Checkpoint {
        identity,
        position,
        digest,
    }
}

fn resume(root: &Path, mark: &Checkpoint) -> Checkpoint {
    let dir = SessionDirectory::scan(root).unwrap();
    let item = dir.summary("books").unwrap();
    let select = || dir.prepare_resume(&item).unwrap();
    let chosen = select();
    assert_eq!(
        chosen
            .snapshot()
            .first_sequence(&binding(), "start", "盘点"),
        Ok(1)
    );
    let view = chosen.preview_inputs(mark).unwrap();
    assert!(view.checkpoint() == *mark);
    assert!(view.find("unit").unwrap().request == request());
    let mut wrong = mark.clone();
    wrong.digest[0] ^= 1;
    assert_eq!(select().resume_at_inputs(&wrong).err(), Some(Error::Stale));
    let mut writer = chosen.resume_at_inputs(mark).unwrap();
    let held = writer.inputs().unwrap();
    assert_eq!(held.status("unit"), Some(Status::Held));
    assert!(held.checkpoint() == *mark);
    assert_eq!(writer.change_inputs(&held, request()), Err(Error::Conflict));
    let original = writer.change_inputs(&view, request()).unwrap();
    assert!(!original.fresh);
    assert_eq!(original.position, 1);
    let cancel = Request {
        id: "undo".into(),
        operator: "host".into(),
        change: Change::Withdraw {
            target: "unit".into(),
        },
    };
    assert!(writer.change_inputs(&held, cancel).unwrap().fresh);
    writer.inputs().unwrap().checkpoint()
}

fn retire(root: &Path, source: &SessionDirectory, mark: &Checkpoint) {
    let item = source.summary("books").unwrap();
    assert_eq!(item.binding(), &binding());
    let receipt = source.retire(&item, "end", Some(mark)).unwrap();
    assert!(receipt.remaining_inputs);
    files(root, 3);
    let reopened = SessionDirectory::scan(root).unwrap();
    assert_eq!(
        reopened.retirement("books").unwrap().as_ref(),
        Some(&receipt)
    );
    let done = reopened.finish_retirement(&receipt).unwrap();
    assert!(!done.remaining_inputs);
    assert_eq!(done.selection, receipt.selection);
    assert!(!root.join("books.inputs").exists());
    files(root, 2);
}

fn step(root: &Path, dir: &SessionDirectory, action: &str) {
    match action {
        "new" => drop(dir.create(binding()).unwrap()),
        "rename" => {
            Session::open(root, binding())
                .unwrap()
                .rename("op", 0, "复核")
                .unwrap();
        }
        "confirm" => {
            let item = dir.summary("books").unwrap();
            let snap = dir.preview(&item).unwrap();
            assert_eq!(
                snap.rename_sequence(&binding(), "op", 0, "复核").unwrap(),
                Some(1)
            );
            assert_eq!(snap.title(), Some("复核"));
        }
        "retire" => {
            let item = dir.summary("books").unwrap();
            assert_eq!(dir.retire(&item, "end", None).unwrap().revision, 1);
        }
        "receipt" => {
            let receipt = dir.retirement("books").unwrap().unwrap();
            assert_eq!(receipt.operation, "end");
            assert_eq!(receipt.revision, 1);
            assert!(!receipt.remaining_inputs);
        }
        "queue" => admit(root, dir),
        "read" => {
            let mut s = Session::open(root, binding()).unwrap();
            let view = s.inputs().unwrap();
            assert_eq!(view.records().len(), 1);
            assert!(view.records()[0].request == request());
        }
        _ => panic!(),
    }
}

fn child(root: &Path, mask: &str, saved: &str, fault: Option<&str>) -> String {
    let mut cmd = Command::new("/bin/sh");
    cmd.env_clear()
        .args(["-ec", r#"umask "$1"; shift; exec "$@""#, "case", mask]);
    if let Some(fault) = fault {
        cmd.args(["strace", "-f", "-qq", "-e", "trace=fchmod", "-e"])
            .arg(format!("inject=fchmod:{fault}:when=1"))
            .env("LOUSHANG_SESSION_FAULT", fault);
    }
    let output = cmd
        .arg(std::env::current_exe().unwrap())
        .args(["--exact", "permissions", "--nocapture"])
        .current_dir(root)
        .env("LOUSHANG_SESSION_CASE", saved)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&output.stderr);
    eprintln!("mask {mask}\n{err}");
    assert!(output.status.success());
    if fault.is_some() {
        assert!(err.contains("INJECTED"));
    }
    String::from_utf8(output.stdout).unwrap()
}

fn mask() -> String {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find(|line| line.starts_with("Umask:"))
        .unwrap()
        .to_owned()
}

#[test]
fn permissions() {
    if let Ok(saved) = std::env::var("LOUSHANG_SESSION_CASE") {
        let root = std::env::current_dir().unwrap();
        assert!(
            root.file_name()
                .unwrap()
                .as_encoded_bytes()
                .starts_with(b"session-mode-")
        );
        let before = mask();
        let source = SessionDirectory::scan(&root).unwrap();
        if let Ok(fault) = std::env::var("LOUSHANG_SESSION_FAULT") {
            failed_publication(&source, &saved, &fault);
        } else if let Some(action) = saved.strip_prefix("step/") {
            step(&root, &source, action);
        } else {
            retire(&root, &source, &decode(&saved));
        }
        assert_eq!(mask(), before);
        return;
    }
    for mask in ["0477", "0277"] {
        let home = fresh();
        let root = home.path();
        let saved = child(root, mask, "step/queue", None);
        let mark = decode(
            saved
                .lines()
                .find_map(|s| s.strip_prefix("saved "))
                .unwrap(),
        );
        let last = resume(root, &mark);
        let source = SessionDirectory::scan(root).unwrap();
        let item = source.summary("books").unwrap();
        let key = item.retirement_key(Some(&last));
        child(root, mask, &encode(&last), None);
        let receipt = source.retirement("books").unwrap().unwrap();
        assert_eq!(receipt.operation, "end");
        assert_eq!(receipt.selection, key);
        assert_eq!(receipt.revision, item.revision());
        assert!(!receipt.remaining_inputs);
    }
}

#[test]
fn empty_session_across_processes() {
    for mask in ["0477", "0277"] {
        let home = fresh();
        for (mode, action) in [
            (mask, "new"),
            (mask, "rename"),
            ("0077", "confirm"),
            (mask, "retire"),
            ("0077", "receipt"),
        ] {
            eprintln!("{action}");
            child(home.path(), mode, &format!("step/{action}"), None);
            files(home.path(), 2);
        }
    }
}

// Low-level open interrupts the active turn. Use a separate queue so the
// checkpoint-based takeover in permissions still sees the original leaf.
#[test]
fn queued_session_across_processes() {
    for mask in ["0477", "0277"] {
        let home = fresh();
        child(home.path(), mask, "step/queue", None);
        child(home.path(), "0077", "step/read", None);
        files(home.path(), 3);
    }
}

#[test]
fn reopening_never_repairs_existing_permissions() {
    let home = fresh();
    let root = home.path();
    drop(
        SessionDirectory::scan(root)
            .unwrap()
            .create(binding())
            .unwrap(),
    );
    let path = root.join("books.json");
    let original = fs::read(&path).unwrap();
    let mut held = fs::File::open(&path).unwrap();
    for mode in [0o400, 0o640] {
        held.set_permissions(fs::Permissions::from_mode(mode))
            .unwrap();
        let session = Session::open(root, binding());
        if mode == 0o400 {
            assert!(session.is_ok());
        } else {
            assert_eq!(session.err(), Some(Error::Denied));
        }
        let m = path.metadata().unwrap();
        assert_eq!(m.ino(), held.metadata().unwrap().ino());
        assert_eq!(m.mode() & 0o7777, mode);
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    // Reproduce an unreadable legacy publication, even if this test account
    // can bypass discretionary access checks. Keep an independent handle.
    held.set_permissions(fs::Permissions::from_mode(0o200))
        .unwrap();
    let readable = fs::File::open(&path).is_ok();
    let opened = Session::open(root, binding());
    eprintln!(
        "0200 readable={readable} result={:?}",
        opened.as_ref().err()
    );
    if readable {
        assert!(opened.is_ok());
    } else {
        assert_eq!(opened.err(), Some(Error::Io));
        assert_eq!(
            Session::inspect(root, &binding()).err(),
            Some(Error::Denied)
        );
    }
    let m = path.metadata().unwrap();
    assert_eq!(m.mode() & 0o7777, 0o200);
    assert_eq!(m.ino(), held.metadata().unwrap().ino());
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut held, &mut bytes).unwrap();
    assert_eq!(bytes, original);
}

fn failed_publication(source: &SessionDirectory, action: &str, fault: &str) {
    let error = match fault {
        "error=EPERM" => Error::Io,
        "retval=0" => Error::Denied,
        _ => panic!(),
    };
    match action {
        "marker" => assert_eq!(source.create(binding()).err(), Some(error)),
        "append" | "queue" => {
            let item = source.summary("books").unwrap();
            let mut writer = source.prepare_resume(&item).unwrap().resume().unwrap();
            if action == "queue" {
                assert_eq!(writer.create_inputs().err(), Some(error));
            } else {
                assert_eq!(writer.rename("op", 0, "复核"), Err(error));
            }
            assert_eq!(writer.recover(), Err(Error::Io));
        }
        "finish" => {
            let receipt = source.retirement("books").unwrap().unwrap();
            assert_eq!(receipt.operation, "end");
            assert!(receipt.remaining_inputs);
            assert_eq!(source.finish_retirement(&receipt), Err(error));
        }
        _ => panic!(),
    }
}

#[test]
#[ignore = "需 Linux strace 注入 fchmod 错误或模拟设置未生效"]
fn permission_faults() {
    // With 0277 the file is still readable, so readback alone cannot detect the lost write bit.
    for fault in ["error=EPERM", "retval=0"] {
        let home = fresh();
        let root = home.path();
        let fail = |action| {
            eprintln!("{action} {fault}");
            child(root, "0277", action, Some(fault));
        };
        fail("marker");
        files(root, 0);
        drop(
            SessionDirectory::scan(root)
                .unwrap()
                .create(binding())
                .unwrap(),
        );
        let path = root.join("books.json");
        let original = fs::read(&path).unwrap();
        for action in ["append", "queue"] {
            fail(action);
            files(root, 2);
            assert_eq!(fs::read(&path).unwrap(), original);
        }

        let dir = SessionDirectory::scan(root).unwrap();
        let item = dir.summary("books").unwrap();
        let mut writer = dir.prepare_resume(&item).unwrap().resume().unwrap();
        let mark = writer.create_inputs().unwrap().checkpoint();
        drop(writer);
        let receipt = dir.retire(&item, "end", Some(&mark)).unwrap();
        let pending = fs::read(&path).unwrap();
        fail("finish");
        assert!(!root.join("books.inputs").exists());
        files(root, 2);
        assert_eq!(fs::read(&path).unwrap(), pending);
        let reopened = SessionDirectory::scan(root).unwrap();
        assert_eq!(
            reopened.retirement("books").unwrap().as_ref(),
            Some(&receipt)
        );
        let done = reopened.finish_retirement(&receipt).unwrap();
        assert!(!done.remaining_inputs);
        assert_eq!(done.selection, item.retirement_key(Some(&mark)));
        files(root, 2);
    }
}
