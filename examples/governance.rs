//! The product proposes an edit. A read-only owner reviews it and declines.
use loushang::{
    agent::Failure,
    ai::{Cancellation, Tool, ToolCall},
    harness::{Action, Binding, Entry, Session, governance::*},
};
use std::time::Duration;

struct Notes(String);
#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "仅允许清空便签".into()
    }
    fn revision(&self) -> String {
        "notes-v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "clear".into(),
            description: self.instructions(),
            parameters: serde_json::json!({"type":"object","additionalProperties":false}),
        }]
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        if c.name != "clear" {
            return Request::Observed(Outcome {
                content: "拒绝未知操作".into(),
                failed: true,
            });
        }
        Request::Approval {
            summary: format!("清空便签 {:?}", self.0),
            version: self.0.clone(),
        }
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        v: &str,
        t: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if c.name != "clear" || self.0 != v || t.is_cancelled() {
            return Ok(Outcome {
                content: "没有清空".into(),
                failed: true,
            });
        }
        self.0.clear();
        Ok(Outcome {
            content: "已清空".into(),
            failed: false,
        })
    }
}
struct Reader;
#[async_trait::async_trait]
impl Interaction for Reader {
    fn text(&mut self, s: &str) {
        print!("{s}")
    }
    fn committed(&mut self, e: &Entry) {
        println!("已记录 #{}", e.sequence)
    }
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        if let Action::Propose { summary, .. } = &e.action {
            println!("只读模式拒绝 {summary}");
        }
        Some(false)
    }
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let mut s = Session::open(
        dir.path(),
        Binding {
            session: "demo".into(),
            product: "notes".into(),
            workspace: "private".into(),
            model: "offline".into(),
        },
    )?;
    s.apply(
        "ask",
        Action::Begin {
            prompt: "删除便签".into(),
        },
    )?;
    let mut notes = Notes("周五归还图书".into());
    let c = ToolCall {
        id: "edit".into(),
        name: "clear".into(),
        arguments: serde_json::json!({}),
    };
    s.apply(
        "reply",
        Action::Assistant {
            text: String::new(),
            calls: vec![call_key(&notes, &c).ok_or("未声明能力")?],
        },
    )?;

    let mut run = Run {
        session: &mut s,
        product: &mut notes,
        ui: &mut Reader,
        approval_timeout: Duration::from_secs(120),
    };
    let result = run
        .handle(&c, &Cancellation::new())
        .await
        .map_err(|e| format!("{e:?}"))?;
    println!("{}，当前便签 {}", result.content, notes.0);
    Ok(())
}
