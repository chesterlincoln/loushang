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
        Note {
            note: "verified".into(),
        },
    )
    .unwrap();
    assert_eq!(s.since(4).unwrap().len(), 2);
    assert_eq!(s.state(), &State::Unresolved("a".into()));
    assert_eq!(s.apply("new", begin()), Err(Error::State));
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
        Note {
            note: "checked".into(),
        },
    )
    .unwrap();
    drop(s);
    assert_eq!(
        Session::open(dir.path(), binding()).unwrap().state(),
        &State::Unresolved("a".into())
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
        (r#"{"format":4,"unknown":[]}"#.into(), Error::Version),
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
    assert_eq!(s.rename("title", 1, "title"), Err(Error::Capacity));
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

use loushang::harness::{Disposition, Execution};
fn issued() -> (tempfile::TempDir, Session, Execution) {
    let (dir, mut s) = awaiting();
    assert!(matches!(s.take_execution(), Err(Error::State)));
    assert!(
        s.apply("approve", decision(true, "base", 20))
            .unwrap()
            .permits_execution()
    );
    let exec = s.take_execution().unwrap();
    assert!(
        !s.apply("approve", decision(true, "base", 20))
            .unwrap()
            .permits_execution()
    );
    assert!(matches!(s.take_execution(), Err(Error::State)));
    (dir, s, exec)
}

#[test]
fn only_original_executor_can_close_the_interrupted_batch() {
    for outcome in [
        Disposition::NotStarted,
        Disposition::Failed,
        Disposition::Cancelled,
        Disposition::Succeeded,
    ] {
        let (dir, mut s, exec) = issued();
        let evidence = exec.confirm(outcome);
        assert_eq!(s.reconcile("done", &evidence), Err(Error::State));
        drop(s);
        let mut s = Session::open(dir.path(), binding()).unwrap();
        assert!(matches!(s.take_execution(), Err(Error::State)));
        let event = Settled {
            decision: 4,
            call: "a".into(),
            outcome,
        };
        assert_eq!(s.apply("done", event.clone()), Err(Error::Denied));
        assert_eq!(
            s.apply(
                "check",
                Resolve {
                    note: "done".into()
                }
            ),
            Err(Error::Denied)
        );
        assert_eq!(s.reconcile("approve", &evidence), Err(Error::Conflict));
        assert_eq!(s.state(), &State::Unresolved("a".into()));
        let r = s.reconcile("done", &evidence).unwrap();
        assert!(r.fresh && !r.permits_execution());
        assert_eq!(s.state(), &State::Idle);
        drop(s);
        let mut s = Session::open(dir.path(), binding()).unwrap();
        let second = s.reconcile("done", &evidence).unwrap();
        assert!(!second.fresh && !second.permits_execution());
        assert_eq!(second.sequence, r.sequence);
        assert_eq!(s.reconcile("again", &evidence), Err(Error::State));
        assert_eq!(s.since(5).unwrap().len(), 1);
        assert_eq!(s.since(5).unwrap()[0].action, event);
        s.apply("next", begin()).unwrap();
        assert_eq!(
            s.apply(
                "repeat",
                Assistant {
                    text: "".into(),
                    calls: vec!["a".into()]
                }
            ),
            Err(Error::Conflict)
        );
    }
}

#[test]
fn identical_ids_elsewhere_cannot_settle_or_retrieve_an_ack() {
    let (_d1, mut first, a) = issued();
    let (_d2, mut other, b) = issued();
    first.recover().unwrap();
    other.recover().unwrap();
    let proof = a.confirm(Disposition::Cancelled);
    assert_eq!(other.reconcile("done", &proof), Err(Error::Stale));
    assert_eq!(other.state(), &State::Unresolved("a".into()));
    other
        .reconcile("done", &b.confirm(Disposition::Cancelled))
        .unwrap();
    assert_eq!(other.reconcile("done", &proof), Err(Error::Stale));
    first.reconcile("done", &proof).unwrap();
}

#[test]
fn one_bounded_note_never_substitutes_for_evidence() {
    let (dir, mut s, exec) = issued();
    s.recover().unwrap();
    for note in [" ".into(), "a".repeat(513)] {
        assert_eq!(s.apply("note", Note { note }), Err(Error::Invalid));
    }
    let note = Note {
        note: "备".repeat(170) + "ok",
    };
    assert!(s.apply("note", note.clone()).unwrap().fresh);
    drop(s);
    let mut s = Session::open(dir.path(), binding()).unwrap();
    assert!(!s.apply("note", note.clone()).unwrap().fresh);
    assert_eq!(s.apply("note2", note), Err(Error::State));
    assert_eq!(s.apply("new", begin()), Err(Error::State));
    assert_eq!(
        s.apply(
            "finish",
            Finish {
                success: false,
                reason: "stop".into()
            }
        ),
        Err(Error::State)
    );
    assert_eq!(
        s.apply(
            "result",
            Result {
                call: "a".into(),
                content: "ok".into(),
                failed: false
            }
        ),
        Err(Error::State)
    );
    assert_eq!(s.since(4).unwrap().len(), 2);
    let r = s
        .reconcile("done", &exec.confirm(Disposition::NotStarted))
        .unwrap();
    assert_eq!(r.sequence, 7);
    drop(s);
    assert_eq!(
        Session::inspect(dir.path(), &binding())
            .unwrap()
            .unwrap()
            .state(),
        &State::Idle
    );
}

#[test]
fn same_directory_different_session_is_not_the_original_executor() {
    let (dir, mut s, exec) = issued();
    let mut second_binding = binding();
    second_binding.session = "second".into();
    let mut other = Session::open(dir.path(), second_binding).unwrap();
    for entry in s.since(0).unwrap() {
        other.apply(&entry.op, entry.action.clone()).unwrap();
    }
    let own = other.take_execution().unwrap().confirm(Disposition::Failed);
    let foreign = exec.confirm(Disposition::Failed);
    other.recover().unwrap();
    s.recover().unwrap();
    assert_eq!(other.reconcile("done", &foreign), Err(Error::Stale));
    assert_eq!(other.state(), &State::Unresolved("a".into()));
    assert!(other.since(5).unwrap().is_empty());
    other.reconcile("done", &own).unwrap();
    assert_eq!(other.reconcile("done", &foreign), Err(Error::Stale));
    assert!(other.since(6).unwrap().is_empty());
    s.reconcile("done", &foreign).unwrap();
}

#[test]
fn settlement_discards_the_rest_of_the_batch_and_never_clears_a_later_unknown() {
    let dir = private();
    let mut s = Session::open(dir.path(), binding()).unwrap();
    let mut prior = None;
    for call in ["first", "later"] {
        let tail = format!("{call}-tail");
        s.apply(call, begin()).unwrap();
        s.apply(
            &format!("{call}/batch"),
            Assistant {
                text: "".into(),
                calls: vec![call.into(), tail.clone()],
            },
        )
        .unwrap();
        let n = s
            .apply(
                &format!("{call}/offer"),
                Propose {
                    call: call.into(),
                    summary: "edit".into(),
                    version: "base".into(),
                    expires: 100,
                },
            )
            .unwrap()
            .sequence;
        s.apply(
            &format!("{call}/yes"),
            Decide {
                proposal: n,
                approve: true,
                version: "base".into(),
                now: 1,
            },
        )
        .unwrap();
        let proof = s.take_execution().unwrap().confirm(Disposition::Cancelled);
        s.recover().unwrap();
        if let Some(old) = prior {
            assert_eq!(s.reconcile("new-confirmation", &old), Err(Error::State));
            assert!(!s.reconcile("first/done", &old).unwrap().fresh);
            assert_eq!(s.state(), &State::Unresolved(call.into()));
        }
        s.reconcile(&format!("{call}/done"), &proof).unwrap();
        assert_eq!(
            s.apply(
                &tail,
                Observe {
                    call: tail.clone(),
                    content: "phantom".into(),
                    failed: false
                }
            ),
            Err(Error::State)
        );
        assert_eq!(s.state(), &State::Idle);
        prior = Some(proof);
    }
}

fn write_log(dir: &tempfile::TempDir, format: u32, entries: &[loushang::harness::Entry]) {
    use sha2::{Digest, Sha256};
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(binding(), entries)).unwrap())
    );
    let data =
        serde_json::json!({"format":format,"binding":binding(),"entries":entries,"digest":digest});
    std::fs::write(dir.path().join("s.json"), data.to_string()).unwrap();
}

#[test]
fn historical_note_release_is_visible_but_never_writable() {
    use loushang::harness::Entry;
    let (dir, mut s, _exec) = issued();
    s.recover().unwrap();
    let mut log = s.since(0).unwrap().to_vec();
    drop(s);
    log.push(Entry {
        sequence: 6,
        op: "legacy".into(),
        action: Resolve { note: "ok".into() },
    });
    write_log(&dir, 1, &log);
    let path = dir.path().join("s.json");
    let before = std::fs::read(&path).unwrap();
    let view = Session::inspect(dir.path(), &binding()).unwrap().unwrap();
    assert_eq!(view.state(), &State::Idle);
    assert_eq!(view.since(0).unwrap(), log);
    assert_eq!(
        Session::open(dir.path(), binding()).err(),
        Some(Error::Version)
    );
    assert_eq!(std::fs::read(path).unwrap(), before);
    log[5].action = Note {
        note: "checked".into(),
    };
    write_log(&dir, 1, &log);
    assert_eq!(
        Session::inspect(dir.path(), &binding()).err(),
        Some(Error::Version)
    );
    write_log(&dir, 2, &log);
    assert_eq!(
        Session::inspect(dir.path(), &binding())
            .unwrap()
            .unwrap()
            .state(),
        &State::Unresolved("a".into())
    );
    for (decision, call) in [(3, "a"), (4, "b"), (u64::MAX, "a")] {
        log[5].action = Settled {
            decision,
            call: call.into(),
            outcome: Disposition::Succeeded,
        };
        write_log(&dir, 2, &log);
        assert_eq!(
            Session::inspect(dir.path(), &binding()).err(),
            Some(Error::Corrupt)
        );
    }
}

#[test]
fn marker_replaced_in_same_directory_is_a_different_session() {
    use std::fs;
    let (dir, s, exec) = issued();
    drop(s);
    let proof = exec.confirm(Disposition::Succeeded);
    fs::rename(dir.path().join("s.lock"), dir.path().join("old")).unwrap();
    fs::copy(dir.path().join("old"), dir.path().join("s.lock")).unwrap();
    let mut s = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(s.reconcile("done", &proof), Err(Error::Stale));
    assert_eq!(s.state(), &State::Unresolved("a".into()));
}
#[test]
fn another_prior_request_invalidates_the_receipt_even_at_the_same_location() {
    let (dir, s, exec) = issued();
    let mut log = s.since(0).unwrap().to_vec();
    drop(s);
    log[0].action = Begin {
        prompt: "other".into(),
    };
    write_log(&dir, 1, &log);
    let mut s = Session::open(dir.path(), binding()).unwrap();
    assert_eq!(
        s.reconcile("done", &exec.confirm(Disposition::Succeeded)),
        Err(Error::Stale)
    );
    assert_eq!(s.state(), &State::Unresolved("a".into()));
}
#[test]
fn losing_the_writer_prevents_claim_and_even_repeating_acknowledgements() {
    let (dir, mut s) = awaiting();
    s.apply("yes", decision(true, "base", 10)).unwrap();
    std::fs::rename(dir.path().join("s.lock"), dir.path().join("old")).unwrap();
    assert!(matches!(s.take_execution(), Err(Error::Io)));
    let (dir, mut s, exec) = issued();
    s.recover().unwrap();
    let evidence = exec.confirm(Disposition::Failed);
    let last = s.reconcile("done", &evidence).unwrap();
    std::fs::rename(dir.path().join("s.json"), dir.path().join("old")).unwrap();
    assert_eq!(s.reconcile("done", &evidence), Err(Error::Io));
    assert_eq!(s.rename("title", last.sequence, "title"), Err(Error::Io));
}
