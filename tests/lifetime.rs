use loushang::hosting::*;
use std::time::Duration;
use tokio::time::{sleep, timeout};
const SHORT: Duration = Duration::from_millis(30);
const LIMIT: Duration = Duration::from_secs(5);
fn job(args: &[&str], limit: Duration) -> (tempfile::TempDir, Workspace) {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("task"), "A").unwrap();
    let w = Workspace::open(
        root.path(),
        vec![Grant {
            path: "task".into(),
            writable: true,
        }],
        Command {
            argv: args.iter().copied().map(String::from).collect(),
            timeout: limit,
        },
    )
    .unwrap();
    (root, w)
}
fn slow() -> (tempfile::TempDir, Workspace) {
    job(&["/usr/bin/sleep", "1"], LIMIT)
}
fn start(w: &mut Workspace, signal: &Cancellation) -> Check {
    w.start_check(w.plan(Operation::Check).unwrap(), signal)
        .unwrap()
}
fn status(effect: Effect) -> Status {
    let Effect::Checked { status, .. } = effect else {
        panic!("unexpected write")
    };
    status
}
#[tokio::test]
async fn dropped_legacy_wait_keeps_exact_result_and_holds_slot() {
    let (_root, mut w) = slow();
    let cancel = Cancellation::new();
    let p = w.plan(Operation::Check).unwrap();
    assert!(timeout(SHORT, w.execute(p, &cancel)).await.is_err());
    let check = w.pending_check().unwrap();
    let write = w
        .plan(Operation::Write {
            path: "task".into(),
            text: "B".into(),
        })
        .unwrap();
    assert_eq!(w.execute(write, &cancel).await, Err(Error::Busy));
    assert!(timeout(SHORT, w.finish_check(&check)).await.is_err());
    drop(check);
    sleep(Duration::from_millis(1150)).await;
    let next = w.plan(Operation::Check).unwrap();
    assert!(matches!(w.start_check(next, &cancel), Err(Error::Busy)));
    let recovered = w.pending_check().unwrap();
    assert_eq!(
        status(w.finish_check(&recovered).await.unwrap()),
        Status::Passed
    );
    assert!(w.pending_check().is_none());
    assert_eq!(w.finish_check(&recovered).await, Err(Error::Conflict));
}
#[tokio::test]
async fn wrong_workspace_and_late_control_cannot_claim_or_stop_next() {
    let (_a, mut a) = slow();
    let (_b, mut b) = slow();
    let signal = Cancellation::new();
    let first = start(&mut a, &signal);
    let other = start(&mut b, &signal);
    assert_eq!(a.finish_check(&other).await, Err(Error::Conflict));
    sleep(Duration::from_millis(180)).await;
    first.cancel();
    first.cancel();
    assert_eq!(
        status(a.finish_check(&first).await.unwrap()),
        Status::Cancelled
    );
    assert!(!signal.is_cancelled());
    let next = start(&mut a, &signal);
    first.cancel();
    assert_eq!(a.finish_check(&first).await, Err(Error::Conflict));
    assert_eq!(status(a.finish_check(&next).await.unwrap()), Status::Passed);
    assert_eq!(
        status(b.finish_check(&other).await.unwrap()),
        Status::Passed
    );
}
#[tokio::test]
async fn pre_cancel_refuses_and_parent_stops_admitted_child() {
    let (_root, mut w) = slow();
    let signal = Cancellation::new();
    signal.cancel();
    assert!(matches!(
        w.start_check(w.plan(Operation::Check).unwrap(), &signal),
        Err(Error::Cancelled)
    ));
    assert!(w.pending_check().is_none());
    let signal = Cancellation::new();
    let c = start(&mut w, &signal);
    sleep(Duration::from_millis(180)).await;
    signal.cancel();
    assert_eq!(
        status(
            timeout(Duration::from_secs(3), w.finish_check(&c))
                .await
                .unwrap()
                .unwrap()
        ),
        Status::Cancelled
    );
}
#[tokio::test]
async fn execution_deadline_runs_without_a_waiter() {
    let (_root, mut w) = job(&["/usr/bin/sleep", "2"], Duration::from_millis(420));
    let c = start(&mut w, &Cancellation::new());
    assert!(timeout(SHORT, w.finish_check(&c)).await.is_err());
    sleep(Duration::from_millis(800)).await;
    assert_eq!(
        status(
            timeout(Duration::from_millis(300), w.finish_check(&c))
                .await
                .unwrap()
                .unwrap()
        ),
        Status::Timeout
    );
}
#[tokio::test]
async fn write_stale_and_foreign_plans_never_start() {
    let (root, mut w) = slow();
    let (_other, another) = slow();
    let token = Cancellation::new();
    let write = w
        .plan(Operation::Write {
            path: "task".into(),
            text: "B".into(),
        })
        .unwrap();
    assert!(matches!(w.start_check(write, &token), Err(Error::Denied)));
    assert!(matches!(
        w.start_check(another.plan(Operation::Check).unwrap(), &token),
        Err(Error::Conflict)
    ));
    let p = w.plan(Operation::Check).unwrap();
    std::fs::write(root.path().join("task"), "B").unwrap();
    assert!(matches!(w.start_check(p, &token), Err(Error::Conflict)));
    assert!(w.pending_check().is_none());
}
#[tokio::test]
async fn exit_result_survives_a_late_stop() {
    for (exe, expected) in [
        ("/usr/bin/true", Status::Passed),
        ("/usr/bin/false", Status::Failed),
    ] {
        let (_root, mut w) = job(&[exe], LIMIT);
        let c = start(&mut w, &Cancellation::new());
        sleep(Duration::from_millis(300)).await;
        c.cancel();
        assert_eq!(status(w.finish_check(&c).await.unwrap()), expected);
    }
}
