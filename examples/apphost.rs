//! A local session, a writer and a read-only observer. No API credentials.
use loushang::{
    ai,
    apphost::*,
    harness::{Binding, Session, governance::Turn, plugins::Registry},
    hosting::{Command, Grant, Workspace},
    production::coding::Coding,
};
use serde_json::{Value, json};
use std::{os::unix::fs::PermissionsExt, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("note"), "draft")?;
    let work = Workspace::open(
        root.path(),
        vec![Grant {
            path: "note".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(5),
        },
    )?;
    let private = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let model = ai::Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let session = Session::open(
        private.path(),
        Binding {
            session: "demo".into(),
            product: "coding".into(),
            workspace: work.identity().into(),
            model: model.id().to_string(),
        },
    )?;
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Offline);
    let host = App::open(
        session,
        Coding::new(work, Registry::new(&["read", "write", "verify"])?),
        turn,
    )?;
    let owner = host.take_control()?;
    let reader = host.observer();
    owner.send("first", "修改便签")?;
    let mut cursor = 0;
    loop {
        let v = reader.view(cursor)?;
        cursor = v.cursor;
        for line in v.lines {
            println!("#{} {}", line.sequence, line.text)
        }
        match v.phase {
            Phase::Pending(id) => {
                owner.approve(id, false)?;
            }
            Phase::Idle | Phase::Closed | Phase::Unresolved | Phase::Fault => break,
            _ => {}
        }
        tokio::time::sleep(Duration::from_millis(20)).await
    }
    assert_eq!(reader.view(cursor)?.phase, Phase::Idle);
    assert_eq!(std::fs::read_to_string(root.path().join("note"))?, "draft");
    host.shutdown().await?;
    Ok(())
}

struct Offline;
#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Ok(json!(matches!(
            r.context.messages.last(),
            Some(ai::Message::Tool { .. })
        )))
    }
    async fn send(&self, reply: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        use ai::{Part, Stop};
        if reply == true {
            out.emit(Part::Text("已收到拒绝，便签未修改".into()))
                .await?;
            out.emit(Part::End(Stop::Complete)).await
        } else {
            out.emit(Part::ToolStart {
                index: 0,
                id: "one".into(),
                name: "write".into(),
            })
            .await?;
            out.emit(Part::Arguments {
                index: 0,
                fragment: json!({"path":"note","text":"updated"}).to_string(),
            })
            .await?;
            out.emit(Part::End(Stop::ToolUse)).await
        }
    }
}
