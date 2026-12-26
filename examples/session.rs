//! A local executor outlives the session writer and reports a known final outcome.
//! If the executor disappears without an outcome, keep waiting. Never synthesize one.
use loushang::harness::{Action::*, Binding, Disposition, Error, Session, State};

fn main() -> std::result::Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|_| Error::Io)?;
    let binding = Binding {
        session: "demo".into(),
        product: "notes".into(),
        workspace: "personal".into(),
        model: "offline".into(),
    };
    let mut session = Session::open(dir.path(), binding.clone())?;
    session.apply(
        "start",
        Begin {
            prompt: "保存草稿".into(),
        },
    )?;
    session.apply(
        "reply",
        Assistant {
            text: "准备保存".into(),
            calls: vec!["save".into()],
        },
    )?;
    let proposal = session.apply(
        "ask",
        Propose {
            call: "save".into(),
            summary: "保存到草稿箱".into(),
            version: "v1".into(),
            expires: 100,
        },
    )?;
    let approval = Decide {
        proposal: proposal.sequence,
        approve: true,
        version: "v1".into(),
        now: 80,
    };
    let intent = session.apply("approve", approval.clone())?;
    println!("新执行许可 {}", intent.permits_execution());
    assert!(intent.permits_execution());
    let executor = session.take_execution()?;
    drop(session);
    let mut session = Session::open(dir.path(), binding.clone())?;
    let replay = session.apply("approve", approval.clone())?;
    println!(
        "恢复后 {:?}，重放许可 {}",
        session.state(),
        replay.permits_execution()
    );
    drop(session);
    let mut session = Session::open(dir.path(), binding.clone())?;
    let second = session.apply("approve", approval)?;
    assert!(!second.permits_execution());
    println!("再次恢复后仍待执行方确认 {:?}", session.state());
    session.apply(
        "check",
        Note {
            note: "本地可见草稿，来源仍需确认".into(),
        },
    )?;
    assert!(matches!(session.state(), State::Unresolved(_)));
    // The example executor knows that it never started the save.
    let proof = executor.confirm(Disposition::NotStarted);
    let original = session.reconcile("settle", &proof)?;
    let retry = session.reconcile("settle", &proof)?;
    assert!(original.fresh && !retry.fresh && retry.sequence == original.sequence);
    assert_eq!(session.state(), &State::Idle);
    for entry in session.since(intent.sequence)? {
        println!("{} {:?}", entry.sequence, entry.action);
    }
    Ok(())
}
