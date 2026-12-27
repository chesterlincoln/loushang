//! A local session, a writer and a read-only observer. No API credentials.
use loushang::{
    ai,
    apphost::*,
    harness::{Binding, SessionDirectory, governance::Turn, plugins::Registry},
    hosting::{Command, Grant, WorkspaceRoots},
    production::coding::Coding,
};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    path::Path,
    time::Duration,
};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

#[tokio::main]
async fn main() -> Outcome<()> {
    let local = tempfile::tempdir()?;
    let project = local.path().join("project");
    let active = local.path().join("sessions");
    std::fs::create_dir(&project)?;
    std::fs::write(project.join("note"), "draft")?;
    let roots = WorkspaceRoots::initialize(&project, &active, &[])?;
    let result = visit(&roots, &active).await;
    let binding = roots.verify();
    // No command is approved here. A supervisor of running checks must keep
    // the returned owner until it has resolved any cleanup debt.
    roots.try_release().map_err(|(reason, _)| reason)?;
    binding?;
    check(result?, &project)
}

fn check(end: InteractionEnd, project: &Path) -> Outcome<()> {
    if !matches!(end, InteractionEnd::Finished) {
        return Err("交互未完整结束，请另行检查记录".into());
    }
    if std::fs::read_to_string(project.join("note"))? != "draft" {
        return Err("便签内容意外改变".into());
    }
    Ok(())
}

async fn visit(roots: &WorkspaceRoots, active: &Path) -> Outcome<InteractionEnd> {
    let host = open(roots, active)?;
    let result = tokio::time::timeout(Duration::from_secs(5), refuse(&host)).await;
    // Never skip shutdown on timeout, broken output or a failed query.
    host.shutdown().await?;
    result?
}

fn workspace(roots: &WorkspaceRoots) -> Outcome<loushang::hosting::Workspace> {
    Ok(roots.workspace(
        vec![Grant {
            path: "note".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/test".into(), "-s".into(), "note".into()],
            timeout: Duration::from_secs(5),
        },
    )?)
}

fn open(roots: &WorkspaceRoots, active: &Path) -> Outcome<App> {
    let lease = roots.state_dir()?;
    let work = workspace(roots)?;
    let turn = offline_turn()?;
    let dir = SessionDirectory::scan_checked(active, |f| lease.confirm(f).is_ok())?;
    roots.verify()?;
    let session = dir.create(Binding {
        session: "demo".into(),
        product: "coding".into(),
        workspace: work.identity().into(),
        model: turn.model.id().to_string(),
    })?;
    roots.verify()?;
    let original = roots.clone();
    App::open_guarded(
        session,
        Coding::new(work, Registry::new(&["read", "write", "verify"])?),
        turn,
        move || original.verify().is_ok(),
    )
    .map_err(Into::into)
}

async fn refuse(host: &App) -> Outcome<InteractionEnd> {
    let owner = host.take_control()?;
    let reader = host.observer();
    owner.send("first", "修改便签")?;
    let cursor = observe(&owner, &reader).await?;
    Ok(owner.interaction_end(cursor)?)
}

async fn observe(owner: &Client, reader: &Client) -> Outcome<u64> {
    let mut cursor = 0;
    loop {
        let v = reader.view(cursor)?;
        cursor = v.cursor;
        for line in v.lines {
            writeln!(io::stdout().lock(), "#{} {}", line.sequence, line.text)?;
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
    Ok(cursor)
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

fn offline_turn() -> Outcome<Turn> {
    let model = ai::Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Offline);
    Ok(turn)
}
