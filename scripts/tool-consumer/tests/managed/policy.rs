use super::*;
#[tokio::test]
async fn stale_plans_policy_failure_and_rights_cannot_start() {
    let root = home();
    let m = model();
    let mut inbox = Inbox::new("archive");
    let mut ui = Host {
        allow: true,
        ..Host::default()
    };
    let (mut session, _guard) = bind(&root, &m, &mut inbox, &mut ui);
    let original = publish(&mut session);
    for command in [Only(&[]), ResetAll] {
        assert_eq!(
            session.edit(&original, command).err(),
            Some(Error::Run(Failure::Policy))
        );
    }
    let off = session.edit(&original, Disable("archive")).unwrap();
    let back = session.edit(&off, Reset("archive")).unwrap();
    let denied = session.publish(&back, &[row(false)]).unwrap();
    assert!(denied.active().is_empty());
    let restored = session.publish(&denied, &[row(true)]).unwrap();
    let latest = session.publish(&restored, &[row(true)]).unwrap();
    for stale in [&original, &back, &restored] {
        assert_eq!(
            session
                .start(stale, "stale", "归档", turn(&m, "one"), None)
                .await
                .err(),
            Some(Error::Choice(Choice::Stale))
        );
    }
    assert_eq!(
        session
            .publish(
                &latest,
                &[Registration {
                    source: "plugin".into(),
                    ..row(true)
                }]
            )
            .err(),
        Some(Error::Run(Failure::Policy))
    );
    assert!(session.status().unwrap().published);
    assert_eq!(session.publish(&latest, &[]).err(), Some(Error::Mismatch));
    assert!(!session.status().unwrap().published);
    assert_eq!(
        session
            .start(&latest, "blocked", "归档", turn(&m, "one"), None)
            .await
            .err(),
        Some(Error::Suspended)
    );
    let repaired = session.publish(&latest, &[row(true)]).unwrap();
    assert_complete(
        session
            .start(&repaired, "once", "归档", turn(&m, "one"), None)
            .await,
        1,
    );
    let repub = session
        .publish(
            &repaired,
            &[Registration {
                source: "other".into(),
                ..row(true)
            }],
        )
        .unwrap();
    assert!(
        matches!(session.start(&repub,"repeat","归档",turn(&m,"one"),None).await,Ok(Start::Finished(r)) if r.exit==Exit::Failed(Failure::Duplicate))
    );
    drop(session);
    assert_eq!(ui.asked, 1);
    assert_eq!(inbox.recorded, ["one"]);
    let writer = open(&root, &m);
    assert_eq!(writer.since(0).unwrap()[0].op, "user/once");
    drop(writer);
    root.close().unwrap()
}

#[tokio::test]
async fn same_product_revisions_do_not_restore_old_plan_keys() {
    let root = home();
    let m = model();
    let mut inbox = Inbox::new("archive");
    let mut ui = Host::default();
    let (mut session, _guard) = bind(&root, &m, &mut inbox, &mut ui);
    let mut view = publish(&mut session);
    let mut audit = Audit::default();
    for id in ["a", "b", "c", "d"] {
        view = match id {
            "b" => {
                let off = session.edit(&view, Disable("archive")).unwrap();
                session.edit(&off, Reset("archive")).unwrap()
            }
            "c" => {
                let off = session.publish(&view, &[row(false)]).unwrap();
                session.publish(&off, &[row(true)]).unwrap()
            }
            "d" => session.publish(&view, &[row(true)]).unwrap(),
            _ => view,
        };
        assert_complete(
            session
                .start(&view, id, "归档", turn(&m, id), Some(&mut audit))
                .await,
            1,
        );
    }
    drop(session);
    assert_eq!(inbox.revision, 1);
    assert!(inbox.recorded.is_empty());
    let stamps: std::collections::HashSet<_> =
        audit.0.iter().map(|(_, revision)| revision).collect();
    assert_eq!(stamps.len(), 4);
    let writer = open(&root, &m);
    let keys: std::collections::HashSet<_> = writer
        .since(0)
        .unwrap()
        .iter()
        .filter_map(|e| match &e.action {
            Action::Propose { call, .. } => Some(call.split_once('.').unwrap().1),
            _ => None,
        })
        .collect();
    assert_eq!(keys.len(), 4);
    drop(writer);
    root.close().unwrap()
}

#[tokio::test]
async fn publication_denial_requires_rechecking_status_before_retry() {
    use Check::{Publish, Read};
    let policy = Error::Run(Failure::Policy);
    let first = [(Publish, true), (Read, true)];
    for (stale, checks, error, retained) in [
        (true, vec![(Publish, true), (Read, false)], &policy, false),
        (false, vec![(Publish, false)], &policy, true),
        (false, vec![(Publish, true), (Read, false)], &policy, false),
        (true, first.to_vec(), &Error::Choice(Choice::Stale), false),
        (
            false,
            vec![first[0], first[1], (Publish, false)],
            &policy,
            false,
        ),
        (
            false,
            vec![first[0], first[1], (Publish, true), (Read, false)],
            &policy,
            false,
        ),
    ] {
        let root = home();
        let m = model();
        let mut inbox = Inbox::new("archive");
        let mut ui = Host {
            allow: true,
            ..Host::default()
        };
        let permissions = ui.checks.clone();
        let (mut session, _guard) = bind(&root, &m, &mut inbox, &mut ui);
        let old = publish(&mut session);
        let current = session.publish(&old, &[row(true)]).unwrap();
        let expected = if stale { &old } else { &current };
        let read_denied = checks.last() == Some(&(Read, false));
        permissions.lock().unwrap().extend(checks);
        assert_eq!(
            session.publish(expected, &[row(true)]).err().as_ref(),
            Some(error)
        );
        assert!(permissions.lock().unwrap().is_empty());
        if read_denied {
            permissions.lock().unwrap().push_back((Read, false));
            assert_eq!(session.status().err(), Some(Error::Run(Failure::Policy)));
        }
        // 取回 Read 后，比较同一修订的选择与实际发布状态。
        let status = session.status().unwrap();
        assert_eq!(status.published, retained);
        assert_eq!(status.selection.revision(), current.revision());
        assert_eq!(status.selection.active(), ["archive"]);
        let mut result = session
            .start(&current, "request", "归档", turn(&m, "one"), None)
            .await;
        if !retained {
            assert_eq!(result.err(), Some(Error::Suspended));
            let restored = session.publish(&status.selection, &[row(true)]).unwrap();
            assert_eq!(restored.revision(), current.revision() + 1);
            result = session
                .start(&restored, "request", "归档", turn(&m, "one"), None)
                .await;
        }
        assert_complete(result, 1);
        drop(session);
        assert_eq!(ui.asked, 1);
        assert_eq!(inbox.recorded, ["one"]);
        root.close().unwrap();
    }
}

#[test]
fn loss_of_the_original_controller_is_permanent_for_this_binding() {
    let root = home();
    let m = model();
    let mut inbox = Inbox::new("archive");
    let mut host = Host::default();
    let disconnected = host.disconnected.clone();
    let (mut session, _guard) = bind(&root, &m, &mut inbox, &mut host);
    let v = publish(&mut session);
    disconnected.store(true, Ordering::SeqCst);
    assert_eq!(session.status().err(), Some(Error::Run(Failure::Policy)));
    disconnected.store(false, Ordering::SeqCst);
    assert_eq!(
        session.publish(&v, &[row(true)]).err(),
        Some(Error::Run(Failure::Policy))
    );
    drop(session);
    root.close().unwrap();
}

#[test]
fn reports_distinguish_recovery_paths_without_showing_input() {
    for choice in [
        Choice::Invalid,
        Choice::Duplicate,
        Choice::Limit,
        Choice::Stale,
    ] {
        let expected = choice.to_string();
        assert_eq!(Error::Choice(choice).to_string(), expected);
    }
    assert_eq!(
        Error::Session(Storage::Io).to_string(),
        Storage::Io.to_string()
    );
    assert!(
        Error::Run(Failure::Policy)
            .to_string()
            .contains("核对原状态")
    );
    assert!(Error::Mismatch.to_string().contains("不匹配"));
    assert!(Error::Suspended.to_string().contains("重新发布"));
}
