//! Script a repair as a trusted host, without connecting to a model.
use loushang::{
    ai::{Cancellation, ToolCall},
    harness::{Action, Binding, Entry, Session, governance::*, plugins::Registry},
    hosting::{Command, Grant, Workspace},
    production::coding::Coding,
};
use serde_json::json;
use std::{os::unix::fs::PermissionsExt, time::Duration};

struct DemoOwner;
#[async_trait::async_trait]
impl Interaction for DemoOwner {
    fn text(&mut self, text: &str) {
        println!("{text}")
    }
    fn committed(&mut self, _: &Entry) {}
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        if let Action::Propose { summary, .. } = &e.action {
            println!("{summary}");
        }
        Some(true) // Only this isolated demonstration.
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let root = dir.path().join("project");
    std::fs::create_dir(&root)?;
    std::fs::write(root.join("source"), "wrong")?;
    std::fs::write(root.join("expected"), "fixed")?;
    let w = Workspace::open(
        root,
        vec![
            Grant {
                path: "source".into(),
                writable: true,
            },
            Grant {
                path: "expected".into(),
                writable: false,
            },
        ],
        Command {
            argv: vec!["/usr/bin/cmp".into(), "source".into(), "expected".into()],
            timeout: Duration::from_secs(5),
        },
    )?;
    let mut session = Session::open(
        dir.path(),
        Binding {
            session: "repair".into(),
            product: "coding".into(),
            workspace: w.identity().into(),
            model: "offline".into(),
        },
    )?;
    let mut coding = Coding::new(w, Registry::new(&["read", "write", "verify"])?);
    let calls = [
        ("read", json!({"path":"source"})),
        ("verify", json!({})),
        ("write", json!({"path":"source","text":"fixed"})),
        ("verify", json!({})),
    ];
    session.apply(
        "begin",
        Action::Begin {
            prompt: "修复文件".into(),
        },
    )?;
    for (index, (name, arguments)) in calls.into_iter().enumerate() {
        let c = ToolCall {
            id: index.to_string(),
            name: name.into(),
            arguments,
        };
        session.apply(
            &c.id,
            Action::Assistant {
                text: String::new(),
                calls: vec![call_key(&coding, &c).ok_or("未提供工具")?],
            },
        )?;
        let mut run = Run {
            session: &mut session,
            product: &mut coding,
            ui: &mut DemoOwner,
            approval_timeout: Duration::from_secs(10),
        };
        let result = run
            .handle(&c, &Cancellation::new())
            .await
            .map_err(|e| format!("{e:?}"))?;
        println!("{name} {}", result.content);
    }
    session.apply(
        "end",
        Action::Finish {
            success: true,
            reason: "normal".into(),
        },
    )?;
    println!("{:?}", coding.work(&session));
    Ok(())
}
