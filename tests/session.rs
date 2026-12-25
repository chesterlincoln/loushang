use loushang::harness::{
    Action::{self, *},
    Binding, Error, Session, State,
};

fn binding() -> Binding {
    Binding {
        session: "s".into(),
        product: "desk".into(),
        workspace: "root".into(),
        model: "provider:endpoint:model".into(),
    }
}
fn begin() -> Action {
    Begin {
        prompt: "write".into(),
    }
}
fn proposal() -> Action {
    Propose {
        call: "a".into(),
        summary: "change".into(),
        version: "base".into(),
        expires: 100,
    }
}
fn awaiting() -> (tempfile::TempDir, Session) {
    let dir = private();
    let mut s = Session::open(dir.path(), binding()).unwrap();
    s.apply("1", begin()).unwrap();
    s.apply(
        "2",
        Assistant {
            text: "update".into(),
            calls: vec!["a".into()],
        },
    )
    .unwrap();
    s.apply("3", proposal()).unwrap();
    (dir, s)
}
fn decision(approve: bool, version: &str, now: u64) -> Action {
    Decide {
        proposal: 3,
        approve,
        version: version.into(),
        now,
    }
}
#[test]
fn expired_and_stale_approvals_do_not_advance() {
    let (_dir, mut s) = awaiting();
    assert_eq!(
        s.apply("x", decision(true, "base", 100)),
        Err(Error::Expired)
    );
    assert_eq!(
        s.apply("x", decision(true, "edited", 10)),
        Err(Error::Stale)
    );
    assert_eq!(
        s.apply("rewind", decision(true, "base", 1)),
        Err(Error::Expired)
    );
    assert_eq!(s.state(), &State::Pending(3));
    assert!(s.since(3).unwrap().is_empty());
    assert_eq!(s.since(4), Err(Error::Invalid));
    s.apply("no", decision(false, "base", 110)).unwrap();
    assert_eq!(s.state(), &State::Running);
    assert!(s.apply("yes", decision(true, "base", 10)).is_err());
}
#[test]
fn unknown_effect_blocks_new_work_and_old_permissions() {
    let (_dir, mut s) = awaiting();
    let action = decision(true, "base", 20);
    assert!(s.apply("approve", action.clone()).unwrap().fresh);
    assert!(s.apply("begin", begin()).is_err());
    s.recover().unwrap();
    assert_eq!(s.state(), &State::Unresolved("a".into()));
    assert!(!s.apply("approve", action).unwrap().fresh);
    assert_eq!(s.apply("approve", begin()), Err(Error::Conflict));
    assert!(s.apply("new", begin()).is_err());
    s.recover().unwrap();
    s.apply(
        "resolve",
        Resolve {
            note: "verified".into(),
        },
    )
    .unwrap();
    assert_eq!(s.since(4).unwrap().len(), 2);
    assert_eq!(s.state(), &State::Idle);
    s.apply("new", begin()).unwrap();
}
#[test]
fn recovery_before_intent_never_revives_pending() {
    let (_dir, mut s) = awaiting();
    s.recover().unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(
        s.apply("late", decision(true, "base", 20)),
        Err(Error::State)
    );
    assert!(!s.apply("3", proposal()).unwrap().fresh);
    assert_eq!(s.state(), &State::Idle);
}
#[test]
fn recorded_result_survives_replay_and_blocks_duplicate_ids() {
    let (_dir, mut s) = awaiting();
    s.apply("yes", decision(true, "base", 10)).unwrap();
    let done = Result {
        call: "a".into(),
        content: "ok".into(),
        failed: false,
    };
    s.apply("result", done.clone()).unwrap();
    s.recover().unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert!(!s.apply("result", done).unwrap().fresh);
    s.apply("new", begin()).unwrap();
    assert_eq!(
        s.apply(
            "bad",
            Assistant {
                text: "again".into(),
                calls: vec!["a".into()]
            }
        ),
        Err(Error::Conflict)
    );
}

#[test]
fn a_fresh_refusal_is_not_an_execution_permit() {
    let (_dir, mut s) = awaiting();
    let r = s.apply("deny", decision(false, "base", 12)).unwrap();
    assert!(r.fresh);
    assert!(!r.permits_execution());
    let (_dir, mut s) = awaiting();
    let yes = decision(true, "base", 30);
    assert!(s.apply("allow", yes.clone()).unwrap().permits_execution());
    assert!(!s.apply("allow", yes).unwrap().permits_execution());
}

fn private() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
fn stored(dir: &tempfile::TempDir, accepted: bool) -> Session {
    let mut s = Session::open(dir.path(), binding()).unwrap();
    for e in awaiting().1.since(0).unwrap() {
        s.apply(&e.op, e.action.clone()).unwrap();
    }
    if accepted {
        assert!(
            s.apply("permit", decision(true, "base", 50))
                .unwrap()
                .permits_execution()
        );
    }
    s
}
#[test]
fn exclusive_lock_reopen_and_binding() {
    let dir = private();
    let s = stored(&dir, false);
    assert!(matches!(
        Session::open(dir.path(), binding()),
        Err(Error::Busy)
    ));
    drop(s);
    let mut b = binding();
    b.workspace = "elsewhere".into();
    assert!(matches!(Session::open(dir.path(), b), Err(Error::Binding)));
    let mut s = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(s.since(3).unwrap()[0].action, Interrupt);
    assert_eq!(
        s.apply("late", decision(true, "base", 50)),
        Err(Error::State)
    );
    assert!(!s.apply("1", begin()).unwrap().fresh);
}

#[test]
fn io_failure_after_intent_freezes_until_reopen() {
    use std::fs;
    let dir = private();
    let mut s = stored(&dir, true);
    let path = dir.path().join("s.json");
    let backup = dir.path().join("saved");
    fs::rename(&path, &backup).unwrap();
    fs::create_dir(&path).unwrap();
    assert_eq!(
        s.apply(
            "result",
            Result {
                call: "a".into(),
                content: "saved".into(),
                failed: false
            }
        ),
        Err(Error::Io)
    );
    assert_eq!(s.state(), &State::Executing("a".into()));
    assert!(s.since(4).unwrap().is_empty());
    fs::remove_dir(&path).unwrap();
    fs::rename(backup, path).unwrap();
    assert_eq!(s.apply("late", Interrupt), Err(Error::Io));
    drop(s);
    let mut s = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(s.state(), &State::Unresolved("a".into()));
    assert!(
        !s.apply("permit", decision(true, "base", 50))
            .unwrap()
            .permits_execution()
    );
    assert!(s.apply("next", begin()).is_err());
    s.apply(
        "review",
        Resolve {
            note: "checked".into(),
        },
    )
    .unwrap();
    drop(s);
    assert_eq!(
        Session::open(dir.path(), binding()).unwrap().state(),
        &State::Idle
    );
}

#[test]
fn invalid_version_corruption_missing_log_and_invalid_names() {
    use std::fs;
    let dir = private();
    let mut b = binding();
    b.session = "../other".into();
    assert!(matches!(Session::open(dir.path(), b), Err(Error::Binding)));
    drop(stored(&dir, false));
    let path = dir.path().join("s.json");
    let data = fs::read_to_string(&path).unwrap();
    for (body, err) in [
        (data.replace("\"format\":1", "\"format\":2"), Error::Version),
        (data.replace("write", "wipe"), Error::Corrupt),
        (r#"{"format":2,"unknown":[]}"#.into(), Error::Version),
        ("{".into(), Error::Corrupt),
    ] {
        fs::write(&path, body).unwrap();
        assert_eq!(Session::open(dir.path(), binding()).err(), Some(err));
    }
    fs::remove_file(path).unwrap();
    assert!(matches!(
        Session::open(dir.path(), binding()),
        Err(Error::Corrupt)
    ));
}
#[test]
fn batch_must_be_ordered_and_fully_resolved_before_success() {
    let dir = private();
    let mut s = Session::open(dir.path(), binding()).unwrap();
    s.apply("start", begin()).unwrap();
    let reply = |other: &str| Assistant {
        text: "".into(),
        calls: vec!["a".into(), other.into()],
    };
    assert_eq!(s.apply("batch", reply("a")), Err(Error::Conflict));
    s.apply("batch", reply("b")).unwrap();
    let read = |id: &str| Observe {
        call: id.into(),
        content: "missing".into(),
        failed: true,
    };
    let finish = Finish {
        success: true,
        reason: "complete".into(),
    };
    assert_eq!(s.apply("b", read("b")), Err(Error::State));
    s.apply("a", read("a")).unwrap();
    assert_eq!(s.apply("finish", finish.clone()), Err(Error::State));
    s.apply("b", read("b")).unwrap();
    s.apply("finish", finish).unwrap();
    assert_eq!(s.state(), &State::Idle);
}

#[test]
fn private_directory_and_single_link_required() {
    use std::{fs, os::unix::fs::PermissionsExt};
    let dir = private();
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(
        Session::open(dir.path(), binding()),
        Err(Error::Denied)
    ));
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
    drop(stored(&dir, true));
    fs::hard_link(dir.path().join("s.json"), dir.path().join("extra")).unwrap();
    assert!(matches!(
        Session::open(dir.path(), binding()),
        Err(Error::Denied)
    ));
}

#[test]
fn full_session_only_accepts_closeout() {
    let dir = private();
    let mut s = Session::open(dir.path(), binding()).unwrap();
    s.apply("open", begin()).unwrap();
    let reply = |n| Assistant {
        text: "x".repeat(n),
        calls: vec![],
    };
    assert_eq!(
        s.apply("large", reply(28 * 1024 * 1024)),
        Err(Error::Capacity)
    );
    assert_eq!(s.apply("small", reply(1)), Err(Error::Capacity));
    s.apply(
        "stop",
        Finish {
            success: false,
            reason: "capacity".into(),
        },
    )
    .unwrap();
    assert_eq!(s.state(), &State::Idle);
}
#[test]
fn expired_pending_cannot_revive_after_reopen_with_clock_rollback() {
    let dir = private();
    let mut s = stored(&dir, false);
    assert_eq!(
        s.apply("approval", decision(true, "base", 100)),
        Err(Error::Expired)
    );
    drop(s);
    let mut s = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(s.state(), &State::Idle);
    assert_eq!(
        s.apply("approval", decision(true, "base", 10)),
        Err(Error::State)
    );
    assert_eq!(s.since(3).unwrap()[0].action, Interrupt);
}
