use loushang::{
    agent::InputKind,
    harness::{
        Action, Binding, Error, Session, SessionDirectory, State,
        inputs::{Change, Lane, Receipt, Request, Status},
    },
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
use tempfile::TempDir;
fn binding(id: &str) -> Binding {
    Binding {
        session: id.into(),
        workspace: "shop".into(),
        product: "notes".into(),
        model: "local".into(),
    }
}
fn setup() -> (TempDir, Session) {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let mut s = Session::open(dir.path(), binding("s")).unwrap();
    s.create_inputs().unwrap();
    (dir, s)
}
fn begin(s: &mut Session, op: &str) {
    s.apply(
        op,
        Action::Begin {
            prompt: "汇总退货".into(),
        },
    )
    .unwrap();
}
fn item(id: &str, lane: Lane, text: &str) -> Request {
    Request {
        id: id.into(),
        operator: "host1".into(),
        change: Change::Submit {
            lane,
            text: text.into(),
            configuration: "v3".into(),
        },
    }
}
fn correction(id: &str) -> Request {
    item(id, Lane::Steering, "按门店分组")
}
fn withdraw(id: &str, target: &str) -> Request {
    Request {
        id: id.into(),
        operator: "host2".into(),
        change: Change::Withdraw {
            target: target.into(),
        },
    }
}
fn apply(s: &mut Session, r: Request) -> Result<Receipt, Error> {
    let v = s.inputs()?;
    s.change_inputs(&v, r)
}
#[test]
fn admission_is_not_a_transcript_or_system_notice() {
    assert_eq!(Lane::try_from(InputKind::Mailbox), Err(Error::Denied));
    assert_eq!(Lane::try_from(InputKind::Steering), Ok(Lane::Steering));
    assert_eq!(Lane::try_from(InputKind::FollowUp), Ok(Lane::FollowUp));
    let (d, mut s) = setup();
    assert!(matches!(s.create_inputs(), Err(Error::Conflict)));
    assert_eq!(apply(&mut s, correction("a")), Err(Error::State));
    begin(&mut s, "task");
    let original = fs::read(d.path().join("s.json")).unwrap();
    let requests = [
        item("99", Lane::FollowUp, "再统计退运费"),
        correction("8"),
        item("1", Lane::Steering, " 保留原货币 "),
    ];
    for (index, req) in requests.iter().enumerate() {
        assert_eq!(
            apply(&mut s, req.clone()),
            Ok(Receipt {
                position: index as u64 + 1,
                fresh: true
            })
        );
    }
    let v = s.inputs().unwrap();
    assert_eq!(v.records().len(), 3);
    for (record, req) in v.records().iter().zip(requests) {
        assert!(record.request == req);
        assert_eq!((record.leaf, record.turn), (1, Some(1)));
        assert_eq!(v.status(&req.id), Some(Status::Queued));
    }
    assert_eq!(fs::read(d.path().join("s.json")).unwrap(), original);
    assert_eq!(s.state(), &State::Running);
}
#[test]
fn frozen_identity_and_conflicting_changes() {
    let (_d, mut s) = setup();
    begin(&mut s, "task");
    let v = s.inputs().unwrap();
    s.change_inputs(&v, correction("a")).unwrap();
    let mut actor = correction("a");
    actor.operator = "another".into();
    let mut config = correction("a");
    if let Change::Submit { configuration, .. } = &mut config.change {
        *configuration = "v4".into();
    }
    for req in [
        actor,
        config,
        item("a", Lane::FollowUp, "按门店分组"),
        item("a", Lane::Steering, "按门店分组 "),
        withdraw("a", "a"),
    ] {
        assert_eq!(s.change_inputs(&v, req), Err(Error::Conflict));
    }
    assert_eq!(s.change_inputs(&v, correction("b")), Err(Error::Stale));
    let previous = s.inputs().unwrap();
    s.apply(
        "reply",
        Action::Assistant {
            text: "初稿".into(),
            calls: vec![],
        },
    )
    .unwrap();
    assert_eq!(
        s.change_inputs(&previous, correction("b")),
        Err(Error::Stale)
    );
    assert_eq!(apply(&mut s, correction("a")), Err(Error::Conflict));
    assert_eq!(
        s.change_inputs(&v, correction("a")),
        Ok(Receipt {
            position: 1,
            fresh: false
        })
    );
    assert_eq!(s.inputs().unwrap().records().len(), 1);
}
#[test]
fn withdrawal_is_durable_and_preserves_both_operations() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    let before = s.inputs().unwrap();
    assert_eq!(apply(&mut s, withdraw("w", "a")), Err(Error::State));
    apply(&mut s, correction("a")).unwrap();
    let accepted = s.inputs().unwrap();
    apply(&mut s, withdraw("w", "a")).unwrap();
    assert_eq!(apply(&mut s, withdraw("other", "a")), Err(Error::State));
    assert_eq!(apply(&mut s, withdraw("other", "w")), Err(Error::State));
    assert_eq!(
        apply(&mut s, withdraw("w", "unknown")),
        Err(Error::Conflict)
    );
    drop(s);
    let mut s = Session::open(d.path(), binding("s")).unwrap();
    assert_eq!(
        s.change_inputs(&before, correction("a")),
        Ok(Receipt {
            position: 1,
            fresh: false
        })
    );
    assert_eq!(
        s.change_inputs(&accepted, withdraw("w", "a")),
        Ok(Receipt {
            position: 2,
            fresh: false
        })
    );
    let view = s.inputs().unwrap();
    assert!(view.find("a").unwrap().request == correction("a"));
    assert!(view.find("w").unwrap().request == withdraw("w", "a"));
    assert_eq!(view.status("a"), Some(Status::Withdrawn(2)));
    assert_eq!(view.status("w"), None);
    assert_eq!(view.records().len(), 2);
}
#[test]
fn h06_selection_does_not_freeze_queue_or_grant_authority() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    let directory = SessionDirectory::scan(d.path()).unwrap();
    assert_eq!(directory.ids(), &["s"]);
    let summary = directory.summary("s").unwrap();
    let first = directory.prepare_resume(&summary).unwrap();
    let second = directory.prepare_resume(&summary).unwrap();
    let before = s.inputs().unwrap();
    s.change_inputs(&before, correction("a")).unwrap();
    let known = s.inputs().unwrap().checkpoint();
    assert!(matches!(first.resume(), Err(Error::Busy)));
    drop(s);
    let mut s = second.resume().unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(s.since(1).unwrap()[0].action, Action::Interrupt);
    let held = s.inputs().unwrap();
    held.verify_prefix(&known).unwrap();
    assert_eq!(held.status("a"), Some(Status::Held));
    assert_eq!(
        s.change_inputs(&before, correction("a")),
        Ok(Receipt {
            position: 1,
            fresh: false
        })
    );
    begin(&mut s, "new");
    assert_eq!(
        s.change_inputs(&held, withdraw("w", "a")),
        Err(Error::Stale)
    );
    assert_eq!(apply(&mut s, correction("a")), Err(Error::Conflict));
    apply(&mut s, correction("b")).unwrap();
    let now = s.inputs().unwrap();
    assert_eq!(now.turn(), Some(3));
    assert_eq!(now.status("a"), Some(Status::Held));
    assert_eq!(now.status("b"), Some(Status::Queued));
    apply(&mut s, withdraw("w", "a")).unwrap();
    assert_eq!(s.inputs().unwrap().status("a"), Some(Status::Withdrawn(3)));
    assert_eq!(s.since(0).unwrap().len(), 3);
}
#[test]
fn unchanged_idle_snapshot_cannot_write_through_new_writer() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    apply(&mut s, item("a", Lane::FollowUp, "月报")).unwrap();
    s.apply(
        "done",
        Action::Finish {
            success: true,
            reason: "ok".into(),
        },
    )
    .unwrap();
    let old = s.inputs().unwrap();
    assert_eq!(old.status("a"), Some(Status::Held));
    drop(s);
    let mut s = Session::open(d.path(), binding("s")).unwrap();
    assert_eq!(s.change_inputs(&old, withdraw("w", "a")), Err(Error::Stale));
    assert!(apply(&mut s, withdraw("w", "a")).unwrap().fresh);
}
#[test]
fn pending_and_running_command_do_not_gain_or_lose_authority() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    s.apply(
        "ask",
        Action::Assistant {
            text: String::new(),
            calls: vec!["copy".into()],
        },
    )
    .unwrap();
    let proposal = s
        .apply(
            "proposal",
            Action::Propose {
                call: "copy".into(),
                summary: "copy table".into(),
                version: "v1".into(),
                expires: 9,
            },
        )
        .unwrap()
        .sequence;
    apply(&mut s, correction("a")).unwrap();
    assert_eq!(s.state(), &State::Pending(proposal));
    let ok = s
        .apply(
            "yes",
            Action::Decide {
                proposal,
                approve: true,
                version: "v1".into(),
                now: 3,
            },
        )
        .unwrap();
    assert!(ok.permits_execution());
    apply(&mut s, item("b", Lane::FollowUp, "导出表格")).unwrap();
    assert_eq!(s.state(), &State::Executing("copy".into()));
    drop(s);
    let mut s = Session::open(d.path(), binding("s")).unwrap();
    assert_eq!(s.state(), &State::Unresolved("copy".into()));
    assert_eq!(apply(&mut s, correction("c")), Err(Error::State));
    for id in ["a", "b"] {
        assert_eq!(s.inputs().unwrap().status(id), Some(Status::Held));
    }
    apply(&mut s, withdraw("w", "b")).unwrap();
    assert_eq!(s.state(), &State::Unresolved("copy".into()));
}
#[test]
fn capacity_reserves_every_withdrawal() {
    let (_d, mut s) = setup();
    begin(&mut s, "task");
    for req in [
        correction(""),
        correction("bad/id"),
        item("x", Lane::Steering, " \n\t"),
        item("x", Lane::Steering, &"好".repeat(1366)),
    ] {
        assert_eq!(apply(&mut s, req), Err(Error::Invalid));
    }
    let text = "\0".repeat(4096);
    let mut base = s.inputs().unwrap();
    for n in 0..64 {
        s.change_inputs(&base, item(&format!("q{n}"), Lane::FollowUp, &text))
            .unwrap();
        base = s.inputs().unwrap();
    }
    assert_eq!(
        s.change_inputs(&base, correction("overflow")),
        Err(Error::Capacity)
    );
    for n in 0..64 {
        s.change_inputs(&base, withdraw(&format!("w{n}"), &format!("q{n}")))
            .unwrap();
        base = s.inputs().unwrap();
    }
    assert_eq!(base.records().len(), 128);
    assert_eq!(base.status("q63"), Some(Status::Withdrawn(128)));
    assert_eq!(
        s.change_inputs(&base, correction("overflow")),
        Err(Error::Capacity)
    );
}
#[test]
fn missing_corrupt_and_unsafe_files_never_become_empty() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    apply(&mut s, correction("a")).unwrap();
    drop(s);
    let file = d.path().join("s.inputs");
    let original = fs::read(&file).unwrap();
    fs::remove_file(&file).unwrap();
    let mut s = Session::open(d.path(), binding("s")).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Stale)));
    assert!(matches!(s.create_inputs(), Err(Error::State)));
    assert!(!file.exists());
    symlink("s.json", &file).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Denied)));
    fs::remove_file(&file).unwrap();
    fs::write(&file, &original).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Denied)));
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    let mut altered = original.clone();
    let i = altered.windows(5).position(|p| p == b"host1").unwrap();
    altered[i + 4] = b'2';
    fs::write(&file, &altered).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Corrupt)));
    fs::write(&file, &original[..8]).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Corrupt)));
    let future = String::from_utf8(original)
        .unwrap()
        .replacen("\"format\":1", "\"format\":2", 1);
    fs::write(&file, future).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Version)));
}
#[test]
fn old_checkpoint_detects_rollbacks_across_writers() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    let file = d.path().join("s.inputs");
    apply(&mut s, correction("a")).unwrap();
    let bytes = fs::read(&file).unwrap();
    let original = s.inputs().unwrap().checkpoint();
    apply(&mut s, withdraw("w", "a")).unwrap();
    let later = s.inputs().unwrap();
    later.verify_prefix(&original).unwrap();
    let mark = later.checkpoint();
    fs::write(file, &bytes).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Stale)));
    drop(s);
    let mut s = Session::open(d.path(), binding("s")).unwrap();
    let recovered = s.inputs().unwrap();
    assert_eq!(recovered.verify_prefix(&mark), Err(Error::Stale));
    assert_eq!(
        s.change_inputs(&later, withdraw("z", "a")),
        Err(Error::Stale)
    );
    // An alternate history of identical length must fail a saved digest too.
    let mut wrong = original.clone();
    wrong.digest[0] ^= 1;
    assert_eq!(recovered.verify_prefix(&wrong), Err(Error::Stale));
}
#[test]
fn different_queue_binding_and_same_length_session_fork() {
    let (d, mut s) = setup();
    begin(&mut s, "task");
    apply(&mut s, correction("a")).unwrap();
    let view = s.inputs().unwrap();
    let file = d.path().join("s.inputs");
    let mut other = Session::open(d.path(), binding("other")).unwrap();
    other.create_inputs().unwrap();
    begin(&mut other, "task");
    assert_eq!(
        other.change_inputs(&view, correction("b")),
        Err(Error::Stale)
    );
    assert_eq!(
        other.inputs().unwrap().verify_prefix(&view.checkpoint()),
        Err(Error::Stale)
    );
    drop(other);
    fs::copy(&file, d.path().join("other.inputs")).unwrap();
    let mut other = Session::open(d.path(), binding("other")).unwrap();
    assert!(matches!(other.inputs(), Err(Error::Binding)));
    let (d2, mut second) = setup();
    begin(&mut second, "different");
    drop(second);
    fs::copy(&file, d2.path().join("s.inputs")).unwrap();
    let mut second = Session::open(d2.path(), binding("s")).unwrap();
    assert!(matches!(second.inputs(), Err(Error::Corrupt)));
}
#[test]
fn process_exit_preserves_admission_without_drop() {
    const KEY: &str = "HIN01_FIXTURE";
    if let Some(path) = std::env::var_os(KEY) {
        let mut s = Session::open(std::path::Path::new(&path), binding("s")).unwrap();
        s.create_inputs().unwrap();
        begin(&mut s, "task");
        apply(&mut s, correction("a")).unwrap();
        apply(&mut s, item("b", Lane::FollowUp, "退货明细")).unwrap();
        apply(&mut s, withdraw("w", "b")).unwrap();
        std::process::exit(7);
    }
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "process_exit_preserves_admission_without_drop"])
        .env(KEY, dir.path())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(7));
    let directory = SessionDirectory::scan(dir.path()).unwrap();
    let mut resumed = directory
        .prepare_resume(&directory.summary("s").unwrap())
        .unwrap()
        .resume()
        .unwrap();
    let view = resumed.inputs().unwrap();
    assert_eq!(view.records().len(), 3);
    assert!(view.find("a").unwrap().request == correction("a"));
    assert_eq!(view.status("a"), Some(Status::Held));
    assert_eq!(view.status("b"), Some(Status::Withdrawn(3)));
    assert_eq!(resumed.state(), &State::Idle);
}

#[test]
fn hard_links_and_oversized_files_cannot_hit_the_cache() {
    let (dir, mut s) = setup();
    begin(&mut s, "task");
    apply(&mut s, correction("a")).unwrap();
    let file = dir.path().join("s.inputs");
    let alias = dir.path().join("alias");
    fs::hard_link(&file, &alias).unwrap();
    assert!(matches!(s.inputs(), Err(Error::Denied)));
    fs::remove_file(alias).unwrap();
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .unwrap()
        .set_len(2 * 1024 * 1024 + 1)
        .unwrap();
    assert!(matches!(s.inputs(), Err(Error::Capacity)));
}
#[test]
fn full_width_identifiers_and_invalid_fields() {
    let (_dir, mut s) = setup();
    begin(&mut s, "task");
    let id = "a".repeat(96);
    let request = Request {
        id: id.clone(),
        operator: "O".repeat(96),
        change: Change::Submit {
            lane: Lane::FollowUp,
            text: "好".repeat(1365) + "x",
            configuration: "_".repeat(96),
        },
    };
    let mut bad = request.clone();
    bad.operator.push('a');
    assert_eq!(apply(&mut s, bad), Err(Error::Invalid));
    let mut bad = request.clone();
    if let Change::Submit { configuration, .. } = &mut bad.change {
        configuration.push('b');
    }
    assert_eq!(apply(&mut s, bad), Err(Error::Invalid));
    assert_eq!(
        apply(&mut s, correction(&"a".repeat(97))),
        Err(Error::Invalid)
    );
    assert_eq!(
        apply(&mut s, withdraw("w", "bad/target")),
        Err(Error::Invalid)
    );
    assert_eq!(
        apply(&mut s, request.clone()),
        Ok(Receipt {
            position: 1,
            fresh: true
        })
    );
    assert!(s.inputs().unwrap().find(&id).unwrap().request == request);
    let mut cancel = withdraw(&"w".repeat(96), &id);
    cancel.operator = "o".repeat(96);
    assert_eq!(
        apply(&mut s, cancel),
        Ok(Receipt {
            position: 2,
            fresh: true
        })
    );
}
#[test]
fn unwritable_directory_blocks_create_and_withdraw_before_publish() {
    if rustix::process::getuid().is_root() {
        return;
    }
    let (dir, mut s) = setup();
    let mut empty = Session::open(dir.path(), binding("empty")).unwrap();
    begin(&mut s, "task");
    apply(&mut s, correction("a")).unwrap();
    let prior = s.inputs().unwrap();
    let bytes = fs::read(dir.path().join("s.inputs")).unwrap();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500)).unwrap();
    let creation = empty.create_inputs();
    let withdrawal = s.change_inputs(&prior, withdraw("w", "a"));
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(creation, Err(Error::Io)));
    assert_eq!(withdrawal, Err(Error::Io));
    assert!(!dir.path().join("empty.inputs").exists());
    assert_eq!(fs::read(dir.path().join("s.inputs")).unwrap(), bytes);
    assert!(matches!(empty.inputs(), Err(Error::Io)));
    assert!(matches!(s.inputs(), Err(Error::Io)));
    drop(s);
    let directory = SessionDirectory::scan(dir.path()).unwrap();
    let mut recovered = directory
        .prepare_resume(&directory.summary("s").unwrap())
        .unwrap()
        .resume()
        .unwrap();
    let view = recovered.inputs().unwrap();
    view.verify_prefix(&prior.checkpoint()).unwrap();
    assert!(view.find("w").is_none());
    assert_eq!(view.status("a"), Some(Status::Held));
}

#[test]
fn the_queue_follows_confirmed_bytes_and_the_session_follows_the_writer() {
    let (dir, mut s) = setup();
    begin(&mut s, "task");
    apply(&mut s, correction("a")).unwrap();
    let base = s.inputs().unwrap();
    let queue = dir.path().join("s.inputs");
    let replace = |file: &std::path::Path| {
        let other = dir.path().join("copy");
        fs::copy(file, &other).unwrap();
        fs::rename(other, file).unwrap();
    };
    replace(&queue);
    s.inputs()
        .unwrap()
        .verify_prefix(&base.checkpoint())
        .unwrap();
    let bytes = fs::read(&queue).unwrap();
    replace(&dir.path().join("s.json"));
    assert_eq!(s.change_inputs(&base, correction("a")), Err(Error::Io));
    assert_eq!(s.change_inputs(&base, withdraw("w", "a")), Err(Error::Io));
    assert_eq!(fs::read(&queue).unwrap(), bytes);
}
