//! A newly allocated private session. Existing or ambiguous submissions
//! must be reconciled with the original authority before choosing to retry.
#[path = "app_pairing/embed.rs"]
mod embed;
use embed::{Desk, settled, setup};
use loushang::{
    ai::Pairing,
    apphost::{App, Error, Phase},
    harness::{Action, Session, SessionDirectory},
};
use std::os::unix::fs::PermissionsExt;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (binding, mut turn, counts) = setup(true)?;
    let (op, text) = ("a", "question");
    turn.options.pairing = Pairing::DropUnpaired;
    match App::check_pairing(&turn) {
        Err(Error::StrictPairingRequired) => {
            println!("装配已停止。请严格配对，原输入已保留。")
        }
        Err(other) => return Err(other.into()),
        Ok(()) => return Err("unexpected policy".into()),
    }

    // The operator explicitly selected strict pairing for this new session.
    turn.options.pairing = Pairing::Strict;
    App::check_pairing(&turn)?;
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let session = SessionDirectory::scan(home.path())?.create(binding.clone())?;
    let app = App::open(session, Desk(counts.clone()), turn)?;
    let result = async {
        let writer = app.take_control()?;
        if !writer.send(op, text)? {
            return Err(Error::Conflict);
        }
        settled(&writer).await
    }
    .await;
    app.shutdown().await?;
    if result?.phase != Phase::Idle {
        return Err("check the original session".into());
    }

    let snap = Session::inspect(home.path(), &binding)?.ok_or("unknown source")?;
    let receipt = embed::receipt(&snap, &binding, op, text)?.ok_or("unknown input")?;
    let log = snap.since(0)?;
    if receipt != 1
        || log.len() != 3
        || !matches!(&log[1].action,Action::Assistant {text,calls} if text=="done" && calls.is_empty())
        || !matches!(log[2].action, Action::Finish { success: true, .. })
        || counts.read() != [1; 4]
    {
        return Err("check the original session".into());
    }
    println!(
        "receipt={receipt} head={} sent={}",
        snap.revision(),
        counts.read()[3]
    );
    Ok(())
}
