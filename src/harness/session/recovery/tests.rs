use super::*;
use crate::harness::{Action, Binding};
use std::os::unix::fs::PermissionsExt;

fn registered() -> (tempfile::TempDir, Session, ExecutionRecovery) {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "notes".into(),
        product: "save".into(),
        workspace: "local".into(),
        model: "offline".into(),
    };
    let mut writer = Session::open(dir.path(), binding).unwrap();
    let inbox = writer.execution_recovery().unwrap();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: "save".into(),
            },
        )
        .unwrap();
    writer
        .apply(
            "reply",
            Action::Assistant {
                text: String::new(),
                calls: vec!["first".into(), "second".into()],
            },
        )
        .unwrap();
    (dir, writer, inbox)
}

fn propose(writer: &mut Session, call: &str) -> Action {
    let offer = writer
        .apply(
            call,
            Action::Propose {
                call: call.into(),
                summary: "save".into(),
                version: "one".into(),
                expires: 100,
            },
        )
        .unwrap();
    Action::Decide {
        proposal: offer.sequence,
        approve: true,
        version: "one".into(),
        now: 9,
    }
}

#[test]
fn manual_decision_stays_with_the_caller() {
    let (_dir, mut writer, mut inbox) = registered();
    let approval = propose(&mut writer, "first");
    assert!(
        writer
            .apply("allow", approval.clone())
            .unwrap()
            .permits_execution()
    );
    let proof = writer.take_execution().unwrap();
    assert!(!writer.apply("allow", approval).unwrap().permits_execution());
    assert!(matches!(writer.take_execution(), Err(Error::State)));
    drop(writer);
    assert_eq!(proof.call(), "first");
    assert!(inbox.take().unwrap().is_none());
}

#[test]
fn failed_approval_sync_does_not_issue_a_reporting_handle() {
    let (dir, mut writer, mut inbox) = registered();
    let binding = writer.binding().clone();
    let approval = propose(&mut writer, "first");
    writer.disk.as_mut().unwrap().fail_sync = true;
    assert_eq!(writer.apply("allow", approval), Err(Error::Io));
    assert!(matches!(writer.execution_recovery(), Err(Error::Io)));
    assert!(matches!(writer.take_execution(), Err(Error::Io)));
    assert!(matches!(inbox.take(), Err(Error::Busy)));
    drop(writer);
    assert!(inbox.take().unwrap().is_none());
    let mut reopened = Session::open(dir.path(), binding).unwrap();
    assert_eq!(reopened.state(), &State::Unresolved("first".into()));
    assert!(matches!(reopened.take_execution(), Err(Error::State)));
}

#[test]
fn next_approval_cannot_replace_a_missing_acknowledgement() {
    for acknowledged in [false, true] {
        let (_dir, mut writer, mut inbox) = registered();
        let approval = propose(&mut writer, "first");
        writer.apply("allow", approval).unwrap();
        writer.retain_execution().unwrap();
        writer
            .apply(
                "saved",
                Action::Result {
                    call: "first".into(),
                    content: "ok".into(),
                    failed: false,
                },
            )
            .unwrap();
        // Inject a skipped release to exercise the occupied-slot guard.
        if acknowledged {
            writer.release_execution().unwrap();
        }
        let next = propose(&mut writer, "second");
        writer.apply("again", next).unwrap();
        assert_eq!(
            writer.retain_execution(),
            if acknowledged {
                Ok(())
            } else {
                Err(Error::State)
            }
        );
        assert!(matches!(writer.take_execution(), Err(Error::State)));
        drop(writer);
        let proof = inbox.take().unwrap().unwrap();
        assert_eq!(proof.call(), if acknowledged { "second" } else { "first" });
        assert!(inbox.take().unwrap().is_none());
    }
}
