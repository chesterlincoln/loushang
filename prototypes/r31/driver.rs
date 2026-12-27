use loushang::{
    agent::{Exit, Failure},
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Message, Output, Part, Request,
        Stop, ToolCall,
    },
    harness::{
        Action, Binding, Entry, Session, State,
        governance::{Interaction, Start, Turn},
        live::Trial,
        tools::{Change::*, Error, Registration},
    },
};
use serde_json::{Value, json};
use std::{fs::Permissions, os::unix::fs::PermissionsExt};
use tool_consumer::Inbox;

#[derive(Default)]
struct Owner {
    allow: bool,
    asked: usize,
}

#[async_trait::async_trait]
impl Interaction for Owner {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        self.asked += 1;
        Some(self.allow)
    }
}

fn table(allowed: bool) -> [Registration; 1] {
    [Registration {
        name: "archive".into(),
        source: "local".into(),
        allowed,
    }]
}

fn call() -> ToolCall {
    ToolCall {
        id: "one".into(),
        name: "archive".into(),
        arguments: json!({}),
    }
}

fn session(root: &tempfile::TempDir) -> Session {
    Session::open(
        root.path(),
        Binding {
            session: "same".into(),
            product: "inbox".into(),
            workspace: "local".into(),
            model: turn(false).model.id().to_string(),
        },
    )
    .unwrap()
}
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

#[tokio::test]
async fn old_call_dies_even_when_product_revision_never_changed() {
    for by_policy in [false, true] {
        let root = home();
        let mut product = Inbox::new("archive");
        let mut writer = Trial::bind(session(&root), &mut product, &["archive"]).unwrap();
        let view = writer.publish(&writer.view(), &table(true)).unwrap();
        writer.stage_for_probe(&call()).unwrap();
        let off = if by_policy {
            writer.publish(&view, &table(false))
        } else {
            writer.edit(&view, Disable("archive"))
        }
        .unwrap();
        assert!(off.active().is_empty());
        let restored = if by_policy {
            writer.publish(&off, &table(true))
        } else {
            writer.edit(&off, ResetAll)
        }
        .unwrap();
        assert_eq!(restored.active(), view.active());
        let mut ui = Owner {
            allow: true,
            asked: 0,
        };
        assert_eq!(
            writer
                .handle(&call(), &mut ui, &Cancellation::new())
                .await
                .unwrap_err(),
            Failure::Policy
        );
        assert_eq!(ui.asked, 0);
        assert_eq!(writer.session().state(), &State::Idle);
        assert!(
            matches!(writer.session().since(2).unwrap(),[e] if matches!(e.action, Action::Finish{success:false,..}))
        );
        drop(writer);
        assert!(product.recorded.is_empty());
        assert_eq!(product.revision, 1);
        root.close().unwrap();
    }
}

#[tokio::test]
async fn independent_writers_and_reopen_do_not_share_a_plan() {
    let a = home();
    let b = home();
    let mut pa = Inbox::new("archive");
    let mut pb = Inbox::new("archive");
    let mut x = Trial::bind(session(&a), &mut pa, &["archive"]).unwrap();
    let mut y = Trial::bind(session(&b), &mut pb, &["archive"]).unwrap();
    let old = x.publish(&x.view(), &table(true)).unwrap();
    y.publish(&y.view(), &table(true)).unwrap();
    assert_eq!(y.edit(&old, ResetAll).err(), Some(Error::Stale));
    assert_ne!(
        x.stage_for_probe(&call()).unwrap(),
        y.stage_for_probe(&call()).unwrap()
    );
    x.edit(&old, Only(&[])).unwrap();
    assert_eq!(y.view().active(), ["archive"]);
    // 同名会话的调用不受另一位写者关停影响。
    let mut ui = Owner {
        allow: true,
        asked: 0,
    };
    let fresh = y
        .handle(&call(), &mut ui, &Cancellation::new())
        .await
        .unwrap();
    assert_eq!(ui.asked, 1);
    assert!(!fresh.failed);
    assert_eq!(fresh.content, "已记录");
    drop(x);
    let mut reopened = Trial::bind(session(&a), &mut pa, &["archive"]).unwrap();
    assert_eq!(reopened.edit(&old, ResetAll).err(), Some(Error::Stale));
    assert!(reopened.view().active().is_empty());
    drop((reopened, y));
    assert_eq!(pb.recorded, ["one"]);
    assert!(pa.recorded.is_empty());
    a.close().unwrap();
    b.close().unwrap();
}

struct Offline(bool);
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        let tools: Vec<_> = r.context.tools.iter().map(|t| t.name.as_str()).collect();
        if !self.0 {
            assert!(tools.is_empty());
            return Ok(json!("empty"));
        }
        assert_eq!(tools, ["archive"]);
        if let Some(Message::Tool {
            id,
            content,
            failed,
        }) = r.context.messages.last()
        {
            assert_eq!(id, "one");
            assert!(*failed);
            assert_eq!(content, "用户拒绝了本次操作");
            return Ok(json!("refused"));
        }
        Ok(Value::Null)
    }

    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(text) = v.as_str() {
            out.emit(Part::Text(text.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: "one".into(),
            name: "archive".into(),
        })
        .await?;
        out.emit(Part::Arguments {
            index: 0,
            fragment: "{}".into(),
        })
        .await?;
        out.emit(Part::End(Stop::ToolUse)).await
    }
}

fn turn(active: bool) -> Turn {
    let model = Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let mut t = Turn::new(model);
    t.options = CallOptions::with_adapter(Offline(active));
    t
}

#[tokio::test]
async fn agent_sees_selection_and_reset_still_requires_approval() {
    let root = home();
    let mut product = Inbox::new("archive");
    let mut writer = Trial::bind(session(&root), &mut product, &["archive"]).unwrap();
    let mut ui = Owner::default();
    let v = writer.publish(&writer.view(), &table(true)).unwrap();
    let off = writer.edit(&v, Only(&[])).unwrap();
    assert!(
        matches!(writer.start("one","first",turn(false),&mut ui).await,Ok(Start::Finished(r)) if r.exit==Exit::Complete&&r.tools==0)
    );
    writer.edit(&off, ResetAll).unwrap();
    assert!(
        matches!(writer.start("two","second",turn(true),&mut ui).await,Ok(Start::Finished(r)) if r.exit==Exit::Complete&&r.tools==1)
    );
    assert_eq!(ui.asked, 1);
    drop(writer);
    assert!(product.recorded.is_empty());
    root.close().unwrap();
}
