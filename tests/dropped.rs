use loushang::hosting::*;
use std::time::Duration;
#[tokio::test]
async fn no_new_effect_until_previous_command_is_accounted_for() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("task"), "A").unwrap();
    let mut w = Workspace::open(
        root.path(),
        vec![Grant {
            path: "task".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/sleep".into(), "2".into()],
            timeout: Duration::from_secs(5),
        },
    )
    .unwrap();
    let cancel = Cancellation::new();
    let plan = w.plan(Operation::Check).unwrap();
    let abandoned =
        tokio::time::timeout(Duration::from_millis(150), w.execute(plan, &cancel)).await;
    assert!(abandoned.is_err(), "expected pending, got {abandoned:?}");
    let edit = w
        .plan(Operation::Write {
            path: "task".into(),
            text: "B".into(),
        })
        .unwrap();
    assert_eq!(
        w.execute(edit, &cancel).await,
        Err(Error::Busy),
        "new write accepted without rejoining outstanding check"
    );
    let original = w.pending_check().unwrap();
    original.cancel();
    assert!(matches!(
        w.finish_check(&original).await,
        Ok(Effect::Checked {
            status: Status::Cancelled,
            ..
        })
    ));
    assert!(w.pending_check().is_none());
}
