use super::*;
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

#[tokio::test]
async fn cancellation_at_the_read_boundary_prevents_delivery() {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "history".into(),
        product: "office".into(),
        workspace: "local".into(),
        model: "offline".into(),
    };
    drop(Session::open(root.path(), binding.clone()).unwrap());
    let reader = Reader::new(root.path(), binding);
    let signal = Cancellation::new();
    let candidate = reader.prepare(0, &signal).await.unwrap();
    // Reproduce the state at the return of a blocking read, without timers.
    let latest = reader.read(&candidate.cancel).unwrap();
    signal.cancel();
    assert!(matches!(candidate.finish(latest), Err(Stop::Aborted)));
}
