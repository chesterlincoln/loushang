//! Inspect a closed conversation and hand over control, without a Coding product.
use loushang::{
    agent::Failure,
    ai::{self, Cancellation, Catalog, Tool, ToolCall},
    apphost::{App, Error, InteractionEnd},
    harness::{Action, Binding, Session, governance::*},
};
use serde_json::Value;
use std::{os::unix::fs::PermissionsExt, sync::Arc};

// Reading history never needs model access. Do not inherit environment credentials.
struct Offline;

#[async_trait::async_trait]
impl ai::Adapter for Offline {
    fn prepare(&self, _: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Err(ai::CallError::Unsupported)
    }
    async fn send(&self, _: &Value, _: &ai::Output) -> Result<(), ai::CallError> {
        Err(ai::CallError::Unsupported)
    }
}

struct ReadingRoom;
#[async_trait::async_trait]
impl Product for ReadingRoom {
    fn instructions(&self) -> String {
        "阅读历史".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![]
    }
    fn revision(&self) -> String {
        "library.v1".into()
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Observed(Outcome {
            content: "未启用工具".into(),
            failed: true,
        })
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let model = Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let session = interrupted(dir.path(), &model)?;
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Offline);
    let admission = Arc::new(());
    let lease = Arc::downgrade(&admission);
    let app = App::open_guarded(session, ReadingRoom, turn, move || {
        lease.upgrade().is_some()
    })?;
    let handoff = transfer(&app);
    drop(admission);
    let revoked = matches!(app.observer().view(0), Err(Error::Denied));
    app.shutdown().await?;
    handoff?;
    if !revoked {
        return Err("闭馆后仍可查看会话".into());
    }
    println!("书目查询记录可读，控制权已交接");
    Ok(())
}

fn interrupted(
    dir: &std::path::Path,
    model: &ai::Model,
) -> Result<Session, loushang::harness::Error> {
    let binding = Binding {
        session: "shelf".into(),
        product: "library".into(),
        workspace: "reading-room".into(),
        model: model.id().to_string(),
    };
    {
        let mut history = Session::open(dir, binding.clone())?;
        history.apply(
            "question",
            Action::Begin {
                prompt: "查询书目".into(),
            },
        )?;
        history.apply("pause", Action::Interrupt)?;
    }
    Session::open(dir, binding)
}

fn transfer(app: &App) -> Result<(), Error> {
    let observer = app.observer();
    let view = observer.view(0)?;
    assert_eq!(
        view.lines.first().map(|l| l.text.as_str()),
        Some("查询书目")
    );
    assert_eq!(observer.cancel(), Err(Error::Denied));
    let old = app.take_control()?;
    assert!(old.view(0)?.owner);
    let current = app.take_control()?;
    assert_eq!(old.cancel(), Err(Error::Denied));
    assert!(!old.view(0)?.owner);
    assert!(current.view(view.cursor)?.owner);
    current.cancel()?;
    assert!(observer.view(view.cursor)?.lines.is_empty());
    assert_eq!(current.interaction_end(view.cursor)?, InteractionEnd::Ready);
    Ok(())
}
