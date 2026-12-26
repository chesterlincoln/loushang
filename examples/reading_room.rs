//! Inspect a closed conversation and hand over control, without a Coding product.
use loushang::{
    agent::Failure,
    ai::{Cancellation, Catalog, Tool, ToolCall},
    apphost::{App, Error},
    harness::{Action, Binding, Session, governance::*},
};
use std::os::unix::fs::PermissionsExt;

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
    let binding = Binding {
        session: "shelf".into(),
        product: "library".into(),
        workspace: "reading-room".into(),
        model: model.id().to_string(),
    };
    {
        let mut history = Session::open(dir.path(), binding.clone())?;
        history.apply(
            "question",
            Action::Begin {
                prompt: "查询书目".into(),
            },
        )?;
        history.apply("pause", Action::Interrupt)?;
    }
    let app = App::open(
        Session::open(dir.path(), binding)?,
        ReadingRoom,
        Turn::new(model),
    )?;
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
    app.shutdown().await?;
    println!("书目查询记录可读，控制权已交接");
    Ok(())
}
