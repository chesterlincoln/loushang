use loushang::harness::execution_audit::*;
use loushang::harness::{Action::*, Binding, Disposition, Error, Session, State};
use std::path::Path;

const KEY: &str = "box.7";
fn binding() -> Binding {
    Binding {
        session: "dec".into(),
        workspace: "board".into(),
        product: "files".into(),
        model: "offline".into(),
    }
}
fn approve(dir: &Path) -> Session {
    request(dir, "归档", true)
}

fn request(dir: &Path, prompt: &str, approve: bool) -> Session {
    let mut writer = Session::open(dir, binding()).unwrap();
    for (op, a) in [
        (
            "a",
            Begin {
                prompt: prompt.into(),
            },
        ),
        (
            "b",
            Assistant {
                text: String::new(),
                calls: vec![KEY.into()],
            },
        ),
        (
            "c",
            Propose {
                call: KEY.into(),
                summary: "归档项目七".into(),
                version: "v1".into(),
                expires: 10,
            },
        ),
        (
            "d",
            Decide {
                proposal: 3,
                approve,
                version: "v1".into(),
                now: 2,
            },
        ),
    ] {
        writer.apply(op, a).unwrap();
    }
    writer
}

#[test]
fn missing_proof_is_never_a_negative_receipt() {
    let home = home();
    let writer = approve(home.path());
    drop(writer);
    let mut reopened = Session::open(home.path(), binding()).unwrap();
    assert_eq!(reopened.state(), &State::Unresolved(KEY.into()));
    assert!(matches!(reopened.take_execution(), Err(Error::State)));
    reopened
        .apply(
            "note",
            Note {
                note: "可能没发出".into(),
            },
        )
        .unwrap();
    assert_eq!(reopened.state(), &State::Unresolved(KEY.into()));
}

fn order(view: &loushang::harness::SessionSnapshot) -> Order {
    Order {
        source: "home".into(),
        generation: 9,
        executor: "depot".into(),
        id: "archive-7".into(),
        plan: "stored-plan-6".into(),
        call: KEY.into(),
        approval: view.history_checkpoint(4).unwrap(),
    }
}
#[test]
fn cleaning_is_a_separate_fact() {
    use Fact::*;
    let home = home();
    let writer = approve(home.path());
    let view = Session::inspect(home.path(), &binding()).unwrap().unwrap();
    let job = order(&view);
    let facts = [
        Reserved,
        Dispatched,
        Started,
        Finished(Disposition::Succeeded),
        Cleaned,
    ];
    let report = |n| {
        inspect(
            &view,
            &job,
            Some(Trail {
                order: &job,
                facts: &facts[..n],
            }),
        )
        .map(|x| x.executor)
    };
    assert_eq!(
        report(4),
        Ok(Status::AwaitingCleanup(Disposition::Succeeded))
    );
    assert_eq!(
        report(5),
        Ok(Status::ConfirmedCleanup(Disposition::Succeeded))
    );
    assert!(matches!(writer.state(), State::Executing(_)));
}

fn home() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    std::fs::set_permissions(folder.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    folder
}

fn snapshot(path: &Path) -> loushang::harness::SessionSnapshot {
    Session::inspect(path, &binding()).unwrap().unwrap()
}

#[test]
fn recheck_does_not_consume_a_late_confirmation() {
    use Fact::*;
    let folder = home();
    let path = folder.path();
    let mut writer = approve(path);
    let proof = writer
        .take_execution()
        .unwrap()
        .confirm(Disposition::NotStarted);
    let original = order(&snapshot(path));
    drop(writer);
    let show = |facts: &[Fact]| {
        inspect(
            &snapshot(path),
            &original,
            Some(Trail {
                order: &original,
                facts,
            }),
        )
    };
    let held = [Reserved, Finished(Disposition::NotStarted), Cleaned];
    assert_eq!(show(&held).unwrap().session, SessionRecord::Approved);
    assert_eq!(snapshot(path).revision(), 4);
    let mut writer = Session::open(path, binding()).unwrap();
    assert_eq!(
        show(&held).unwrap().session,
        SessionRecord::Interrupted { noted: false }
    );
    writer
        .apply(
            "observe",
            Note {
                note: "有人反馈成功".into(),
            },
        )
        .unwrap();
    assert_eq!(
        show(&held).unwrap().session,
        SessionRecord::Interrupted { noted: true }
    );
    assert!(writer.reconcile("sealed", &proof).unwrap().fresh);
    assert!(!writer.reconcile("sealed", &proof).unwrap().fresh);
    writer
        .apply(
            "new",
            Begin {
                prompt: "下一次".into(),
            },
        )
        .unwrap();
    assert_eq!(
        show(&held).unwrap().session,
        SessionRecord::Settled(Disposition::NotStarted)
    );
    let other = [
        Reserved,
        Dispatched,
        Started,
        Finished(Disposition::Succeeded),
        Cleaned,
    ];
    assert_eq!(show(&other), Err(Error::Conflict));
    assert_eq!(show(&other[..2]).unwrap().executor, Status::Dispatched);
    assert_eq!(show(&other[..3]), Err(Error::Conflict));
    assert_eq!(show(&other[..4]), Err(Error::Conflict));
    assert_eq!(snapshot(path).revision(), 8);
}

#[test]
fn changed_sources_and_out_of_order_facts_do_not_match() {
    use Fact::*;
    let folder = home();
    let path = folder.path();
    let _writer = approve(path);
    let view = snapshot(path);
    let original = order(&view);
    let check =
        |job: &Order, facts: &[Fact]| inspect(&view, &original, Some(Trail { order: job, facts }));
    for mut job in [
        Order {
            source: "elsewhere".into(),
            ..original.clone()
        },
        Order {
            executor: "second".into(),
            ..original.clone()
        },
        Order {
            plan: "replacement".into(),
            ..original.clone()
        },
        Order {
            generation: 10,
            ..original.clone()
        },
        Order {
            id: "another".into(),
            ..original.clone()
        },
    ] {
        assert_eq!(check(&job, &[Reserved]), Err(Error::Stale));
        job.call = "other".into();
        assert_eq!(inspect(&view, &job, None), Err(Error::Stale));
    }
    for at in 0..4 {
        let wrong = Order {
            approval: view.history_checkpoint(at).unwrap(),
            ..original.clone()
        };
        assert_eq!(
            inspect(&view, &wrong, None),
            Err(if at == 0 {
                Error::Invalid
            } else {
                Error::Stale
            })
        );
    }
    let no = Finished(Disposition::NotStarted);
    for facts in [
        &[][..],
        &[Dispatched],
        &[Reserved, Dispatched, Dispatched],
        &[Reserved, Started],
        &[Reserved, Dispatched, Started, no],
        &[Reserved, Finished(Disposition::Succeeded)],
        &[Reserved, Dispatched, Cleaned],
        &[Reserved, no, Cleaned, Cleaned],
    ] {
        assert_eq!(check(&original, facts), Err(Error::Corrupt));
    }
    assert_eq!(
        inspect(&view, &original, None).unwrap().executor,
        Status::Missing
    );
}

#[test]
fn online_history_preserves_the_original_observation() {
    use Fact::*;
    let folder = home();
    let path = folder.path();
    let mut writer = approve(path);
    let original = order(&snapshot(path));
    writer
        .apply(
            "ok",
            Result {
                call: KEY.into(),
                content: "已送达".into(),
                failed: false,
            },
        )
        .unwrap();
    let view = snapshot(path);
    let check = |d| {
        inspect(
            &view,
            &original,
            Some(Trail {
                order: &original,
                facts: &[Reserved, Dispatched, Started, Finished(d), Cleaned],
            }),
        )
    };
    assert_eq!(check(Disposition::Failed), Err(Error::Conflict));
    assert_eq!(
        check(Disposition::Succeeded).unwrap().session,
        SessionRecord::Online { failed: false }
    );
    let incomplete = inspect(&view, &original, None).unwrap();
    assert_eq!(incomplete.executor, Status::Missing);
    assert_eq!(incomplete.session, SessionRecord::Online { failed: false });
}

#[test]
fn dispatch_alone_does_not_prove_a_start() {
    use Fact::*;
    let folder = home();
    let _owner = approve(folder.path());
    let view = snapshot(folder.path());
    let job = order(&view);
    let trail = [
        Reserved,
        Dispatched,
        Finished(Disposition::NotStarted),
        Cleaned,
    ];
    let read = |n| {
        inspect(
            &view,
            &job,
            Some(Trail {
                order: &job,
                facts: &trail[..n],
            }),
        )
        .unwrap()
        .executor
    };
    assert_eq!(read(1), Status::Reserved);
    assert_eq!(read(2), Status::Dispatched);
    assert_eq!(read(3), Status::AwaitingCleanup(Disposition::NotStarted));
    assert_eq!(read(4), Status::ConfirmedCleanup(Disposition::NotStarted));
    let invalid = Order {
        generation: 0,
        ..job.clone()
    };
    assert_eq!(inspect(&view, &invalid, None), Err(Error::Invalid));
    let second = home();
    let mut writer = Session::open(second.path(), binding()).unwrap();
    writer
        .apply(
            "a",
            Begin {
                prompt: "其他任务".into(),
            },
        )
        .unwrap();
    assert_eq!(
        inspect(&snapshot(second.path()), &job, None),
        Err(Error::Stale)
    );
}

#[test]
fn failed_online_report_must_match_the_executor_before_cleanup() {
    use Fact::*;
    let folder = home();
    let path = folder.path();
    let mut writer = approve(path);
    let original = order(&snapshot(path));
    writer
        .apply(
            "failure",
            Result {
                call: KEY.into(),
                content: "终止".into(),
                failed: true,
            },
        )
        .unwrap();
    let view = snapshot(path);
    let read = |d| {
        inspect(
            &view,
            &original,
            Some(Trail {
                order: &original,
                facts: &[Reserved, Dispatched, Started, Finished(d)],
            }),
        )
    };
    assert_eq!(read(Disposition::Succeeded), Err(Error::Conflict));
    for d in [Disposition::Failed, Disposition::Cancelled] {
        let seen = read(d).unwrap();
        assert_eq!(seen.executor, Status::AwaitingCleanup(d));
        assert_eq!(seen.session, SessionRecord::Online { failed: true });
    }
}

#[test]
fn an_equally_long_history_does_not_authorize_a_different_task() {
    let original = home();
    let _first = approve(original.path());
    let job = order(&snapshot(original.path()));
    let second = home();
    let _changed = request(second.path(), "整理", true);
    let different = snapshot(second.path());
    assert_eq!(different.revision(), job.approval.revision());
    assert_eq!(inspect(&different, &job, None), Err(Error::Stale));
    let third = home();
    let _denied = request(third.path(), "归档", false);
    let denied = snapshot(third.path());
    assert_eq!(inspect(&denied, &order(&denied), None), Err(Error::Stale));
}
