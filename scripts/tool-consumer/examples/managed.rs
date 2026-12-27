//! 本地宿主只装配一项归档工具。先隐藏，再恢复，并拒绝本次归档。
#[path = "../offline.rs"]
mod offline;
use loushang::{
    agent::Exit,
    ai::{Catalog, Model},
    harness::{
        Action, Binding, Entry, ExecutionRecovery, Session,
        governance::{Interaction, Start},
        managed::{Access, Control, Managed},
        tools::{Change, Registration},
    },
};
use std::{
    fs::Permissions,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
};
use tool_consumer::Inbox;

struct Local;
impl Control for Local {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        if b.product != "inbox" || b.session != "demo" || b.workspace != "private" {
            return false;
        }
        match a {
            Access::Bind(_, names) => names == ["archive"],
            Access::Publish(rows) => matches!(rows,[r] if r.name=="archive"&&r.source=="local"),
            Access::Edit(Change::Disable("archive") | Change::Reset("archive"))
            | Access::Read
            | Access::Run { recorded: false } => true,
            _ => false,
        }
    }
}

#[async_trait::async_trait]
impl Interaction for Local {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let (root, model, writer) = prepare()?;
    let binding = writer.binding().clone();
    let mut inbox = Inbox::new("archive");
    let mut host = Local;
    let (mut session, mut recovery) =
        Managed::bind(writer, &mut inbox, &mut host, model.clone(), &["archive"])?;
    let mut out = io::stdout().lock();
    request(&mut session, &model, &mut out).await?;
    drop(session);
    let writer = Session::open(root.path(), binding)?;
    verify(writer, &mut recovery, &inbox)?;
    root.close()?;
    writeln!(out, "恢复后仍需批准。模型已收到拒绝，实际归档 0 项。")?;
    Ok(out.flush()?)
}

fn prepare() -> Result<(tempfile::TempDir, Model, Session)> {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let model = Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let binding = Binding {
        session: "demo".into(),
        product: "inbox".into(),
        workspace: "private".into(),
        model: model.id().to_string(),
    };
    let writer = Session::open(root.path(), binding)?;
    Ok((root, model, writer))
}

async fn request(session: &mut Managed<'_>, model: &Model, out: &mut impl Write) -> Result<()> {
    let initial = session.status()?.selection;
    let published = session.publish(
        &initial,
        &[Registration {
            name: "archive".into(),
            source: "local".into(),
            allowed: true,
        }],
    )?;
    let off = session.edit(&published, Change::Disable("archive"))?;
    writeln!(out, "关闭归档后，候选工具有 {} 项", off.active().len())?;
    let on = session.edit(&off, Change::Reset("archive"))?;
    let result = session
        .start(&on, "request", "归档", offline::turn(model, "one"), None)
        .await?;
    if !matches!(result,Start::Finished(report) if report.exit==Exit::Complete) {
        return Err("请核对原会话和执行责任，切勿重发".into());
    }
    Ok(())
}

// 这里只清理本次模拟的私有目录。实际失联时必须保留执行凭据和原存储。
fn verify(writer: Session, recovery: &mut ExecutionRecovery, inbox: &Inbox) -> Result<()> {
    let history = writer.since(0)?;
    if recovery.take()?.is_some()
        || !inbox.recorded.is_empty()
        || !history
            .iter()
            .any(|e| matches!(e.action, Action::Decide { approve: false, .. }))
        || !history
            .iter()
            .any(|e| matches!(&e.action,Action::Assistant{text,..} if text=="已收到拒绝"))
    {
        return Err("未能确认拒绝和模型回执".into());
    }
    Ok(())
}
