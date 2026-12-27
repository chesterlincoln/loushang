use loushang::{
    agent::{Exit, Failure},
    ai::Cancellation,
    harness::{
        Action, Binding, Entry, Error, ResumeSelection, Session, SessionDirectory,
        inputs::{Change, Checkpoint, Lane, Request, Status},
    },
};
use serde_json::json;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use tool_consumer::{Desk, Event};

fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn submit(id: &str, lane: Lane, text: &str, configuration: &str) -> Request {
    Request {
        id: id.into(),
        operator: "editor".into(),
        change: Change::Submit {
            lane,
            text: text.into(),
            configuration: configuration.into(),
        },
    }
}

#[tokio::test]
async fn order_and_retry() {
    for profile in ["west", "east"] {
        let root = home();
        let mut desk = Desk::start(root.path(), profile, |_| Ok(())).unwrap();
        let later = submit("90", Lane::FollowUp, "列标题", profile);
        let r = desk.change(later.clone()).unwrap();
        assert!(r.fresh);
        let retry = desk.change(later).unwrap();
        assert!(!retry.fresh && retry.position == r.position);
        assert_eq!(
            desk.change(submit("90", Lane::FollowUp, "写摘要", profile)),
            Err(Error::Conflict)
        );
        desk.change(submit("80", Lane::Steering, "按箱", profile))
            .unwrap();
        desk.change(submit("70", Lane::Steering, "按件", profile))
            .unwrap();
        desk.change(submit("60", Lane::Steering, "复核", profile))
            .unwrap();
        desk.change(submit("55", Lane::Steering, "按件", profile))
            .unwrap();
        desk.change(Request {
            id: "50".into(),
            operator: "editor".into(),
            change: Change::Withdraw {
                target: "80".into(),
            },
        })
        .unwrap();
        let calls = Arc::new(Mutex::new(Vec::new()));
        let capture = calls.clone();
        let (report, view) = desk
            .drive(6, Cancellation::new(), move |event| {
                if let Event::Sent(body) = event {
                    capture.lock().unwrap().push(body.clone());
                }
            })
            .await
            .unwrap();
        assert_eq!((report.exit, report.turns), (Exit::Complete, 5));
        assert_eq!(view.status("80"), Some(Status::Withdrawn(6)));
        let order: Vec<_> = view
            .committed()
            .map(|(n, r)| (n, r.position, r.request.id.as_str()))
            .collect();
        assert_eq!(
            order,
            [(3, 3, "70"), (5, 4, "60"), (7, 5, "55"), (9, 1, "90")]
        );
        let expected = ["清点库存", "按件", "复核", "按件", "列标题"];
        let mut history = Vec::new();
        let bodies = calls.lock().unwrap();
        assert_eq!(bodies.len(), 5);
        for (body, task) in bodies.iter().zip(expected) {
            history.push(json!(["user", task]));
            assert_eq!(*body, json!(history));
            history.push(json!(["assistant", format!("{profile}·{task}")]));
        }
    }
}

#[tokio::test]
async fn authority_budget_and_cancel() {
    let root = home();
    assert!(matches!(
        Desk::start(root.path(), "west", |_| Err(Error::Io)),
        Err(Error::Io)
    ));
    for committed in [false, true] {
        let root = home();
        let mut desk = Desk::start(root.path(), "west", |_| Ok(())).unwrap();
        let mut foreign = submit("b", Lane::Steering, "错人", "west");
        foreign.operator = "other".into();
        assert_eq!(desk.change(foreign), Err(Error::Denied));
        assert_eq!(
            desk.change(submit("b", Lane::Steering, "错配置", "east")),
            Err(Error::Denied)
        );
        desk.change(submit("b", Lane::Steering, "改单位", "west"))
            .unwrap();
        let sends = Arc::new(AtomicUsize::new(0));
        let count = sends.clone();
        let token = Cancellation::new();
        let signal = token.clone();
        let (report, view) = desk
            .drive(2, token, move |event| match event {
                Event::Sent(_) => {
                    count.fetch_add(1, Ordering::Relaxed);
                }
                Event::Committed if committed => signal.cancel(),
                Event::Picked if !committed => signal.cancel(),
                _ => {}
            })
            .await
            .unwrap();
        assert_eq!(
            (report.turns, report.exit),
            (1, Exit::Failed(Failure::Cancelled))
        );
        assert_eq!(sends.load(Ordering::Relaxed), 1);
        let source = SessionDirectory::scan(root.path()).unwrap();
        let selected = source
            .prepare_resume(&source.summary("stock").unwrap())
            .unwrap();
        let log = selected.snapshot().since(0).unwrap();
        let (last, prior) = log.split_last().unwrap();
        check_history(prior, committed);
        assert_eq!(last.sequence, if committed { 4 } else { 3 });
        assert_eq!(view.leaf(), last.sequence);
        assert!(matches!(last.action, Action::Finish { success: false, .. }));
        assert_eq!(
            view.status("b"),
            Some(if committed {
                Status::Committed(3)
            } else {
                Status::Held
            })
        );
    }
    let root = home();
    let mut desk = Desk::start(root.path(), "east", |_| Ok(())).unwrap();
    desk.change(submit("x", Lane::Steering, "改单位", "east"))
        .unwrap();
    let (report, view) = desk
        .drive(0, Cancellation::new(), |_| panic!("zero allowance"))
        .await
        .unwrap();
    assert_eq!(report.exit, Exit::Budget);
    assert_eq!(view.status("x"), Some(Status::Held));
}

fn check_history(history: &[Entry], committed: bool) {
    assert_eq!(history.len(), if committed { 3 } else { 2 });
    assert_eq!(history[0].sequence, 1);
    assert_eq!(history[0].op, "user/begin");
    assert!(matches!(&history[0].action,Action::Begin{prompt} if prompt=="清点库存"));
    assert_eq!(history[1].sequence, 2);
    assert!(
        matches!(&history[1].action,Action::Assistant{text,calls} if text=="west·清点库存" && calls.is_empty())
    );
    if committed {
        assert_eq!(history[2].sequence, 3);
        assert!(matches!(&history[2].action,Action::Input(input) if input.lane()==Lane::Steering));
    }
}

// 独立固定原单。子进程传回的摘要只能证明内容未改变。
fn recover(
    selected: ResumeSelection<'_>,
    initial: &Checkpoint,
    head: &Checkpoint,
    committed: bool,
    expected_tail: &Checkpoint,
) -> Result<Session, Error> {
    let expected = [
        Request {
            id: "z".into(),
            operator: "editor".into(),
            change: Change::Submit {
                lane: Lane::Steering,
                text: "按件".into(),
                configuration: "west".into(),
            },
        },
        Request {
            id: "a".into(),
            operator: "editor".into(),
            change: Change::Submit {
                lane: Lane::FollowUp,
                text: "校对".into(),
                configuration: "west".into(),
            },
        },
    ];
    let view = selected.preview_inputs(initial)?;
    if view.checkpoint() != *head || view.records().len() != expected.len() {
        return Err(Error::Stale);
    }
    for (index, (record, request)) in view.records().iter().zip(&expected).enumerate() {
        if record.position != index as u64 + 1
            || record.leaf != 1
            || record.turn != Some(1)
            || &record.request != request
        {
            return Err(Error::Conflict);
        }
    }
    let expected_input = committed.then_some((3, &view.records()[0]));
    if !view.committed().eq(expected_input) {
        return Err(Error::Conflict);
    }
    selected.resume_at_inputs(expected_tail)
}

#[tokio::test]
async fn interrupted() {
    if let Ok(step) = std::env::var("R25_STOP") {
        let root = tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o700))
            .tempdir_in(".")
            .unwrap()
            .keep();
        let source = root.canonicalize().unwrap();
        let mut first = None;
        let mut desk = Desk::start(&source, "west", |mark| {
            first = Some(mark.clone());
            Ok(())
        })
        .unwrap();
        desk.change(submit(
            "z",
            Lane::Steering,
            if matches!(step.as_str(), "bad-picked" | "bad-committed") {
                "按箱"
            } else {
                "按件"
            },
            "west",
        ))
        .unwrap();
        desk.change(submit(
            "a",
            Lane::FollowUp,
            if step == "bad-next-committed" {
                "替换"
            } else {
                "校对"
            },
            "west",
        ))
        .unwrap();
        let start = first.unwrap();
        let mark = desk.checkpoint();
        let directory = SessionDirectory::scan(&source).unwrap();
        let chosen = directory
            .prepare_resume(&directory.summary("stock").unwrap())
            .unwrap();
        let snapshot = chosen.snapshot();
        assert_eq!(snapshot.revision(), 1);
        assert_eq!(
            snapshot
                .first_sequence(snapshot.binding(), "begin", "清点库存")
                .unwrap(),
            1
        );
        let prefix = snapshot.history_checkpoint(1).unwrap();
        let proof = json!([source, start.identity, start.digest, mark.digest, prefix]);
        println!("proof {proof}");
        let _ = desk
            .drive(4, Cancellation::new(), move |event| match event {
                Event::Sent(body) => println!("send {body}"),
                Event::Picked if step.ends_with("picked") => std::process::exit(21),
                Event::Committed if step.ends_with("committed") => std::process::exit(22),
                _ => {}
            })
            .await;
        panic!("未到预期中断点");
    }
    for (step, code, status) in [
        ("picked", 21, Status::Held),
        ("committed", 22, Status::Committed(3)),
        ("bad-picked", 21, Status::Held),
        ("bad-committed", 22, Status::Committed(3)),
        ("bad-next-committed", 22, Status::Committed(3)),
    ] {
        let root = home();
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "interrupted", "--nocapture"])
            .current_dir(root.path())
            .env("R25_STOP", step)
            .output()
            .unwrap();
        assert_eq!(child.status.code(), Some(code), "{:?}", child);
        let output = String::from_utf8(child.stdout).unwrap();
        let sends: Vec<_> = output
            .lines()
            .filter_map(|s| s.strip_prefix("send "))
            .collect();
        assert_eq!(sends, [r#"[["user","清点库存"]]"#]);
        let proof = output
            .lines()
            .find_map(|s| s.strip_prefix("proof "))
            .unwrap();
        let (path, identity, start, digest, prefix): (
            std::path::PathBuf,
            String,
            [u8; 32],
            [u8; 32],
            loushang::harness::HistoryCheckpoint,
        ) = serde_json::from_str(proof).unwrap();
        assert_eq!(path.parent(), Some(root.path()));
        let initial = Checkpoint {
            identity,
            position: 0,
            digest: start,
        };
        let head = Checkpoint {
            position: 2,
            digest,
            ..initial.clone()
        };
        let source = SessionDirectory::scan(&path).unwrap();
        let record = source.summary("stock").unwrap();
        let selected = source.prepare_resume(&record).unwrap();
        let history = selected.snapshot().since(0).unwrap();
        assert_eq!(
            selected.snapshot().since_checkpoint(&prefix).unwrap(),
            &history[1..]
        );
        let binding = Binding {
            session: "stock".into(),
            product: "inventory".into(),
            workspace: "test".into(),
            model: "lab:west:writer".into(),
        };
        assert_eq!(selected.snapshot().binding(), &binding);
        check_history(history, code == 22);
        let view = selected.preview_inputs(&initial).unwrap();
        assert!(view.checkpoint() == head);
        assert_eq!(
            view.status("z"),
            Some(if code == 21 { Status::Queued } else { status })
        );
        assert_eq!(view.status("a"), Some(Status::Queued));
        let before = history.to_vec();
        if step.starts_with("bad-") {
            assert!(matches!(
                recover(selected, &initial, &head, code == 22, &head),
                Err(Error::Conflict)
            ));
            let fresh = SessionDirectory::scan(&path).unwrap();
            let check = fresh
                .prepare_resume(&fresh.summary("stock").unwrap())
                .unwrap();
            assert_eq!(check.snapshot().since(0).unwrap(), before);
            assert!(check.preview_inputs(&initial).unwrap().checkpoint() == head);
            continue;
        }
        assert!(matches!(
            recover(selected, &initial, &head, code == 22, &initial),
            Err(Error::Stale)
        ));
        let mut session = recover(
            source.prepare_resume(&record).unwrap(),
            &initial,
            &head,
            code == 22,
            &head,
        )
        .unwrap();
        let (last, prefix) = session.since(0).unwrap().split_last().unwrap();
        assert_eq!(prefix, before);
        assert_eq!(last.sequence, if code == 21 { 3 } else { 4 });
        assert!(matches!(last.action, Action::Interrupt));
        let view = session.inputs().unwrap();
        assert!(view.checkpoint() == head);
        assert_eq!(view.status("z"), Some(status));
        assert_eq!(view.status("a"), Some(Status::Held));
    }
}

#[tokio::test]
async fn arrivals_after_first_reply() {
    for late in [false, true] {
        let root = home();
        let mut desk = Desk::start(root.path(), "west", |_| Ok(())).unwrap();
        desk.change(submit("z", Lane::FollowUp, "列标题", "west"))
            .unwrap();
        let mut polls = 0;
        let (report, view) = desk
            .drive_with(
                4,
                Cancellation::new(),
                |_| {},
                |active| {
                    polls += 1;
                    if polls == 1 + usize::from(late) {
                        active
                            .change(submit("a", Lane::Steering, "按箱", "west"))
                            .unwrap();
                    }
                    Ok(())
                },
            )
            .await
            .unwrap();
        assert_eq!(view.find("a").unwrap().leaf, 2);
        if late {
            assert_eq!(
                (report.turns, report.exit),
                (1, Exit::Failed(Failure::Policy))
            );
            assert_eq!(view.status("z"), Some(Status::Held));
            assert_eq!(view.status("a"), Some(Status::Held));
        } else {
            assert_eq!((report.turns, report.exit), (3, Exit::Complete));
            assert_eq!(view.status("z"), Some(Status::Committed(5)));
            assert_eq!(view.status("a"), Some(Status::Committed(3)));
        }
    }
}

#[tokio::test]
async fn lost_control_between_pick_and_commit() {
    let root = home();
    let mut desk = Desk::start(root.path(), "west", |_| Ok(())).unwrap();
    desk.change(submit("b", Lane::Steering, "按箱", "west"))
        .unwrap();
    let mark = desk.checkpoint().clone();
    let retired = desk.retirement();
    let result = desk
        .drive(3, Cancellation::new(), move |event| match event {
            Event::Picked => retired.cancel(),
            Event::Committed => panic!("旧代写入"),
            Event::Sent(body) => assert_eq!(*body, json!([["user", "清点库存"]])),
        })
        .await;
    assert!(matches!(result, Err(Failure::Policy)));
    let source = SessionDirectory::scan(root.path()).unwrap();
    let selected = source
        .prepare_resume(&source.summary("stock").unwrap())
        .unwrap();
    assert_eq!(selected.snapshot().revision(), 2);
    assert_eq!(
        selected.preview_inputs(&mark).unwrap().status("b"),
        Some(Status::Queued)
    );
}

#[tokio::test]
async fn running_admission() {
    for withdraw in [false, true] {
        let root = home();
        let mut desk = Desk::start(root.path(), "west", |_| Ok(())).unwrap();
        desk.change(submit("z", Lane::FollowUp, "标题", "west"))
            .unwrap();
        let mark = desk.checkpoint().clone();
        let mut once = false;
        let (report, view) = desk
            .drive_with(
                3,
                Cancellation::new(),
                |_| {},
                |inbox| {
                    if once {
                        return Ok(());
                    }
                    once = true;
                    let mut request = Request {
                        id: "w".into(),
                        operator: "other".into(),
                        change: Change::Withdraw { target: "z".into() },
                    };
                    assert_eq!(inbox.change(request.clone()), Err(Error::Denied));
                    assert_eq!(
                        inbox.change(submit("a", Lane::Steering, "错配置", "east")),
                        Err(Error::Denied)
                    );
                    assert!(inbox.checkpoint() == &mark);
                    if withdraw {
                        request.operator = "editor".into();
                        assert_eq!(inbox.change(request).unwrap().position, 2);
                    }
                    Ok(())
                },
            )
            .await
            .unwrap();
        assert!(once);
        assert_eq!(report.exit, Exit::Complete);
        if withdraw {
            assert_eq!(report.turns, 1);
            assert_eq!(view.status("z"), Some(Status::Withdrawn(2)));
        } else {
            assert!(view.checkpoint() == mark);
            assert_eq!(report.turns, 2);
            assert_eq!(view.status("z"), Some(Status::Committed(3)));
        }
    }
}

#[tokio::test]
async fn storage_stops_without_report() {
    for committed in [false, true] {
        let root = home();
        let mut desk = Desk::start(root.path(), "west", |_| Ok(())).unwrap();
        desk.change(submit("z", Lane::Steering, "按件", "west"))
            .unwrap();
        let mark = desk.checkpoint().clone();
        let saves = Arc::new(Mutex::new(Vec::new()));
        let seen = saves.clone();
        desk.save_progress(move |entry| {
            seen.lock().unwrap().push(entry.sequence);
            if matches!(entry.action, Action::Input(_)) {
                return Err(Error::Io);
            }
            Ok(())
        });
        let sends = Arc::new(AtomicUsize::new(0));
        let count = sends.clone();
        let result = desk
            .drive_with(
                3,
                Cancellation::new(),
                move |e| {
                    if let Event::Sent(body) = e {
                        assert_eq!(*body, json!([["user", "清点库存"]]));
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                },
                |_| {
                    if committed {
                        Ok(())
                    } else {
                        Err(Failure::Storage)
                    }
                },
            )
            .await;
        assert!(matches!(result, Err(Failure::Storage)));
        assert_eq!(sends.load(Ordering::Relaxed), 1);
        assert_eq!(
            *saves.lock().unwrap(),
            if committed { vec![2, 3] } else { vec![2] }
        );
        let source = SessionDirectory::scan(root.path()).unwrap();
        let selected = source
            .prepare_resume(&source.summary("stock").unwrap())
            .unwrap();
        check_history(selected.snapshot().since(0).unwrap(), committed);
        let view = selected.preview_inputs(&mark).unwrap();
        assert!(view.checkpoint() == mark);
        assert_eq!(
            view.status("z"),
            Some(if committed {
                Status::Committed(3)
            } else {
                Status::Queued
            })
        );
    }
}

#[tokio::test]
async fn missing_external_receipts_preserve_the_last_local_write() {
    for finish in [false, true] {
        let root = home();
        let mut desk = Desk::start(root.path(), "west", |_| Ok(())).unwrap();
        let initial = desk.checkpoint().clone();
        desk.save_progress(|entry| {
            if matches!(entry.action, Action::Finish { .. }) {
                Err(Error::Io)
            } else {
                Ok(())
            }
        });
        let sends = Arc::new(AtomicUsize::new(0));
        let count = sends.clone();
        let expected = submit("late", Lane::Steering, "按件", "west");
        let result = desk
            .drive_with(
                2,
                Cancellation::new(),
                move |event| {
                    if let Event::Sent(_) = event {
                        count.fetch_add(1, Ordering::Relaxed);
                    }
                },
                |inbox| {
                    if finish {
                        return Ok(());
                    }
                    let receipt = inbox.change(expected.clone()).unwrap();
                    assert!(receipt.fresh && receipt.position == 1);
                    // 模拟宿主此时无法独立保存刚确认的队尾。
                    Err(Failure::Storage)
                },
            )
            .await;
        assert!(matches!(result, Err(Failure::Storage)));
        assert_eq!(sends.load(Ordering::Relaxed), 1);
        let directory = SessionDirectory::scan(root.path()).unwrap();
        let selected = directory
            .prepare_resume(&directory.summary("stock").unwrap())
            .unwrap();
        let log = selected.snapshot().since(0).unwrap();
        let view = selected.preview_inputs(&initial).unwrap();
        if finish {
            assert_eq!(log.len(), 3);
            assert!(matches!(
                log[2].action,
                Action::Finish { success: true, .. }
            ));
            assert!(view.checkpoint() == initial);
        } else {
            check_history(log, false);
            let [item] = view.records() else {
                panic!("受理位置变化");
            };
            assert_eq!((item.position, item.leaf, item.turn), (1, 2, Some(1)));
            assert!(item.request == expected);
            assert_eq!(view.status("late"), Some(Status::Queued));
        }
    }
}
