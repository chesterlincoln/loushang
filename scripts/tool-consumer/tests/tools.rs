use loushang::{
    agent::Failure,
    ai::Cancellation,
    harness::{
        Action, Error, Session, State,
        governance::{Product, call_key},
    },
};
use tool_consumer::{Inbox, begin, handle};

const TOOLS: [&str; 2] = ["archive", "bookmark"];

#[tokio::test]
async fn decision_and_effect_survive_reopen_but_authority_does_not() {
    for name in TOOLS {
        for allow in [false, true] {
            let mut inbox = Inbox::new(name);
            let (dir, mut session, call) = begin(&inbox).unwrap();
            assert_eq!(call.name, name);
            let key = call_key(&inbox, &call).unwrap();
            let token = Cancellation::new();
            let out = handle(&mut session, &mut inbox, &call, allow, &token)
                .await
                .unwrap();
            let content = if allow {
                "已记录"
            } else {
                "用户拒绝了本次操作"
            };
            assert_eq!(out.content, content);
            assert_eq!(out.failed, !allow);
            assert_eq!(
                handle(&mut session, &mut inbox, &call, true, &token)
                    .await
                    .unwrap_err(),
                Failure::Policy
            );
            assert_eq!(
                inbox.recorded,
                if allow { vec![call.id.clone()] } else { vec![] }
            );
            session
                .apply(
                    "finish",
                    Action::Finish {
                        success: !out.failed,
                        reason: out.content,
                    },
                )
                .unwrap();
            let binding = session.binding().clone();
            drop(session);
            let mut reopened = Session::open(dir.path(), binding).unwrap();
            assert_eq!(reopened.state(), &State::Idle);
            assert!(matches!(reopened.take_execution(), Err(Error::State)));
            check_history(&reopened, name, key, allow, content);
            drop(reopened);
            dir.close().unwrap();
        }
    }
}

fn check_history(session: &Session, name: &str, key: String, allow: bool, content: &str) {
    let entries = session.since(0).unwrap();
    assert_eq!(entries.len(), 5 + usize::from(allow));
    assert_eq!(
        entries[0].action,
        Action::Begin {
            prompt: "记录收件箱操作".into()
        }
    );
    assert_eq!(
        entries[1].action,
        Action::Assistant {
            text: String::new(),
            calls: vec![key.clone()]
        }
    );
    assert!(
        matches!(&entries[2].action, Action::Propose {call, summary, version, ..}
                if call == &key && summary == &format!("记录 {name}") && version == "inbox/1")
    );
    assert!(
        matches!(&entries[3].action, Action::Decide {proposal, approve, version, ..}
                if *proposal == entries[2].sequence && *approve == allow && version == "inbox/1")
    );
    if allow {
        assert_eq!(
            entries[4].action,
            Action::Result {
                call: key,
                content: content.into(),
                failed: false
            }
        );
    }
    assert_eq!(
        entries.last().unwrap().action,
        Action::Finish {
            success: allow,
            reason: content.into()
        }
    );
}

#[tokio::test]
async fn withdrawal_and_new_revision_invalidate_pending_calls() {
    for name in TOOLS {
        for restore in [false, true] {
            let mut inbox = Inbox::new(name);
            let (dir, mut session, call) = begin(&inbox).unwrap();
            inbox.tool = None;
            assert!(call_key(&inbox, &call).is_none());
            if restore {
                inbox.tool = Some(name);
                inbox.revision = 2;
            }
            let result = handle(&mut session, &mut inbox, &call, true, &Cancellation::new()).await;
            assert_eq!(result.unwrap_err(), Failure::Policy);
            assert!(inbox.recorded.is_empty());
            assert_eq!(session.state(), &State::Idle);
            assert!(
                matches!(session.since(2).unwrap(), [entry] if matches!(entry.action, Action::Finish {success: false, ..}))
            );
            drop(session);
            dir.close().unwrap();
        }
    }
}

#[tokio::test]
async fn cancelled_before_review() {
    let mut inbox = Inbox::new("archive");
    let (dir, mut session, call) = begin(&inbox).unwrap();
    let token = Cancellation::new();
    token.cancel();
    let result = handle(&mut session, &mut inbox, &call, true, &token).await;
    assert_eq!(result.unwrap_err(), Failure::Cancelled);
    assert!(inbox.recorded.is_empty());
    assert_eq!(session.state(), &State::Idle);
    drop(session);
    dir.close().unwrap();
}

// 直接给执行端注入失效条件，检查最后一次复核，不允许产生记录。
#[tokio::test]
async fn executor_rechecks_before_recording() {
    let mut inbox = Inbox::new("archive");
    let (dir, session, call) = begin(&inbox).unwrap();
    let mut wrong_name = call.clone();
    wrong_name.name = "bookmark".into();
    let mut extra_argument = call.clone();
    extra_argument.arguments = serde_json::json!({"extra":1});
    let live = Cancellation::new();
    let stopped = Cancellation::new();
    stopped.cancel();
    for (request, revision, token) in [
        (&wrong_name, "inbox/1", &live),
        (&extra_argument, "inbox/1", &live),
        (&call, "inbox/2", &live),
        (&call, "inbox/1", &stopped),
    ] {
        let denied = inbox.perform(request, revision, token).await.unwrap();
        assert!(denied.failed);
        assert_eq!(denied.content, "未执行");
        assert!(inbox.recorded.is_empty());
    }
    drop(session);
    dir.close().unwrap();
    inbox.tool = None;
    assert!(begin(&inbox).is_err());
}
