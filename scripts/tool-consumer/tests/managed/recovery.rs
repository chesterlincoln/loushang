use super::*;
#[tokio::test]
async fn revoke_and_cancel_have_distinct_recovery_obligations() {
    for phase in ["approval", "decision", "result"] {
        let root = home();
        let m = model();
        let mut inbox = Inbox::new("archive");
        let t = turn(&m, "one");
        let mut host = Host {
            allow: true,
            cancel: (phase == "approval").then(|| t.options.cancellation.clone()),
            revoke_after: Some(phase),
            ..Host::default()
        };
        let (mut managed, mut guard) = bind(&root, &m, &mut inbox, &mut host);
        let view = publish(&mut managed);
        let report = managed.start(&view, "act", "归档", t, None).await;
        match phase {
            "approval" => assert!(
                matches!(report,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Cancelled))
            ),
            "decision" => assert!(
                matches!(report,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Unresolved))
            ),
            _ => assert!(matches!(report, Err(Error::Run(Failure::Policy)))),
        }
        assert!(matches!(guard.take(), Err(Storage::Busy)));
        drop(managed);
        assert_eq!(host.asked, 1);
        assert_eq!(
            inbox.recorded,
            if phase == "result" {
                vec!["one"]
            } else {
                vec![]
            }
        );
        check_recovery(open(&root, &m), &mut guard, phase);
        root.close().unwrap()
    }
}
fn check_recovery(mut writer: Session, guard: &mut ExecutionRecovery, phase: &str) {
    let history = writer.since(0).unwrap();
    let results: Vec<_> = history
        .iter()
        .filter(|e| matches!(e.action, Action::Result { .. }))
        .collect();
    assert_eq!(results.len(), usize::from(phase == "result"));
    if phase == "decision" {
        let execution = guard.take().unwrap().unwrap();
        assert_eq!(execution.decision(), 4);
        assert_eq!(
            writer.state(),
            &State::Unresolved(execution.call().to_string())
        );
        assert!(matches!(writer.execution_recovery(), Err(Storage::State)));
        // 唯一执行方在交付前失权；本地收件箱无外部任务或延迟工作。
        let proof = execution.confirm(Disposition::NotStarted);
        assert!(writer.reconcile("proof", &proof).unwrap().fresh);
        assert!(!writer.reconcile("proof", &proof).unwrap().fresh);
    } else if phase == "approval" {
        assert!(
            !history
                .iter()
                .any(|e| matches!(e.action, Action::Decide { .. }))
        );
    } else {
        assert!(
            matches!(&results[0].action,Action::Result{failed:false,content,..} if content=="已记录")
        );
    }
    assert_eq!(writer.state(), &State::Idle);
    assert!(guard.take().unwrap().is_none());
}

#[tokio::test]
async fn independent_writers_and_reopen_never_recreate_a_call_key() {
    let homes = [home(), home()];
    let m = model();
    let mut previous = None;
    let mut keys = std::collections::HashSet::new();
    for (root, id) in [(&homes[0], "one"), (&homes[1], "one"), (&homes[1], "two")] {
        let mut inbox = Inbox::new("archive");
        let mut host = Host::default();
        let writer = open(root, &m);
        let before = writer.since(0).unwrap().len();
        let (mut managed, _guard) =
            Managed::bind(writer, &mut inbox, &mut host, m.clone(), &["archive"]).unwrap();
        let v = publish(&mut managed);
        if let Some(old) = previous {
            assert_eq!(
                managed.edit(&old, Disable("archive")).err(),
                Some(Error::Choice(Choice::Stale))
            );
        }
        assert_complete(managed.start(&v, id, "归档", turn(&m, id), None).await, 1);
        previous = Some(v);
        drop(managed);
        let writer = open(root, &m);
        let Action::Assistant { calls, .. } = &writer.since(0).unwrap()[before + 1].action else {
            panic!()
        };
        // 去掉协议 ID 的独立摘要，剩下的请求摘要仍然不同。
        assert!(keys.insert(calls[0].split_once('.').unwrap().1.to_owned()));
    }
    for root in homes {
        root.close().unwrap()
    }
}

#[test]
fn lost_writer_blocks_changes_even_after_path_returns() {
    let parent = home();
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(parent.path())
        .unwrap();
    let moved = parent.path().join("moved");
    let m = model();
    let mut inbox = Inbox::new("archive");
    let mut ui = Host::default();
    let (mut session, _guard) = bind(&root, &m, &mut inbox, &mut ui);
    let v = publish(&mut session);
    std::fs::rename(root.path(), &moved).unwrap();
    assert_eq!(
        session.edit(&v, Disable("archive")).err(),
        Some(Error::Session(Storage::Io))
    );
    std::fs::rename(moved, root.path()).unwrap();
    assert_eq!(
        session.publish(&v, &[row(true)]).err(),
        Some(Error::Session(Storage::Io))
    );
    drop(session);
    root.close().unwrap();
    parent.close().unwrap()
}

#[tokio::test]
async fn losing_recovery_before_approval_prevents_delivery_and_leaves_a_duty() {
    let root = home();
    let m = model();
    let mut inbox = Inbox::new("archive");
    let mut host = Host {
        allow: true,
        ..Host::default()
    };
    let (mut session, guard) = bind(&root, &m, &mut inbox, &mut host);
    let view = publish(&mut session);
    drop(guard);
    let result = session
        .start(&view, "job", "归档", turn(&m, "job"), None)
        .await;
    assert!(matches!(result,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Unresolved)));
    drop(session);
    assert_eq!(host.asked, 1);
    assert!(inbox.recorded.is_empty());
    let mut writer = open(&root, &m);
    let log = writer.since(0).unwrap();
    let Action::Propose { call, .. } = &log[2].action else {
        panic!()
    };
    assert!(matches!(
        log[3].action,
        Action::Decide { approve: true, .. }
    ));
    assert_eq!(writer.state(), &State::Unresolved(call.clone()));
    assert!(
        !log.iter()
            .any(|e| matches!(e.action, Action::Result { .. }))
    );
    assert!(matches!(writer.execution_recovery(), Err(Storage::State)));
    drop(writer);
    root.close().unwrap()
}
