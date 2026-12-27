//! 手工提交一次请求。只使用私有临时目录和本地计数。
use loushang::{
    agent::Failure,
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{Action, Binding, Entry, Error, Session, State, governance::*},
};
use std::{fs, os::unix::fs::PermissionsExt, path::Path, time::Duration};

#[derive(Default)]
struct Notes(usize);

#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "save locally".into()
    }
    fn revision(&self) -> String {
        "notes.v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "save".into(),
            description: "save one note".into(),
            parameters: serde_json::json!({"type":"object"}),
        }]
    }
    fn inspect(&self, c: &ToolCall) -> Request {
        Request::Approval {
            summary: "保存本次笔记".into(),
            version: call_key(self, c).unwrap(),
        }
    }
    async fn perform(
        &mut self,
        c: &ToolCall,
        version: &str,
        t: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if t.is_cancelled() || call_key(self, c).as_deref() != Some(version) {
            return Ok(Outcome {
                failed: true,
                content: "未执行".into(),
            });
        }
        self.0 += 1;
        Ok(Outcome {
            failed: false,
            content: "保存完成".into(),
        })
    }
}

struct Owner<'a> {
    approve: bool,
    disrupt: Option<&'a Path>,
}

#[async_trait::async_trait]
impl Interaction for Owner<'_> {
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, e: &Entry) -> Option<bool> {
        assert!(matches!(e.action, Action::Propose { .. }));
        Some(self.approve)
    }
    fn committed(&mut self, e: &Entry) {
        if matches!(e.action, Action::Decide { approve: true, .. })
            && let Some(path) = self.disrupt
        {
            fs::set_permissions(path, fs::Permissions::from_mode(0o500)).unwrap();
        }
    }
}

// Replaying a committed input never enters the model.
struct NoCalls;
#[async_trait::async_trait]
impl ai::Adapter for NoCalls {
    fn prepare(&self, _: ai::Request<'_>) -> Result<serde_json::Value, ai::CallError> {
        panic!("unexpected preparation")
    }
    async fn send(&self, _: &serde_json::Value, _: &ai::Output) -> Result<(), ai::CallError> {
        panic!("unexpected send")
    }
}

async fn demo(approve: bool, lost: bool) {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let path = dir.path();
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let binding = Binding {
        product: "notes".into(),
        workspace: "local".into(),
        session: "writer".into(),
        model: model.id().to_string(),
    };
    let mut s = Session::open(dir.path(), binding.clone()).unwrap();
    let mut p = Notes::default();
    let mut ui = Owner {
        approve,
        disrupt: lost.then_some(path),
    };
    let call = ToolCall {
        id: "one".into(),
        name: "save".into(),
        arguments: serde_json::json!({}),
    };
    let key = call_key(&p, &call).unwrap();
    s.apply(
        "user/ask",
        Action::Begin {
            prompt: "save".into(),
        },
    )
    .unwrap();
    s.apply(
        "call",
        Action::Assistant {
            text: "".into(),
            calls: vec![key.clone()],
        },
    )
    .unwrap();
    let out = Run {
        session: &mut s,
        product: &mut p,
        ui: &mut ui,
        approval_timeout: Duration::from_secs(30),
    }
    .handle(&call, &Cancellation::new())
    .await;
    if lost {
        assert!(matches!(out, Err(Failure::Unresolved)));
        assert_eq!(p.0, 0);
        // Only this test rig controls the original directory and reverses its fault.
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(s.recover(), Err(Error::Io));
        drop(s);
        let mut reopened = Session::open(dir.path(), binding).unwrap();
        assert_eq!(reopened.state(), &State::Unresolved(key));
        assert!(matches!(reopened.take_execution(), Err(Error::State)));
        let mut turn = Turn::new(model);
        turn.options = ai::CallOptions::with_adapter(NoCalls);
        let retry = Run {
            session: &mut reopened,
            product: &mut p,
            ui: &mut ui,
            approval_timeout: Duration::from_secs(30),
        }
        .start("ask", "save", turn)
        .await;
        assert!(matches!(retry, Ok(Start::Replayed(1))));
        assert_eq!(p.0, 0);
        println!("批准后原目录变为只读，未进入计数器。同一请求只返回原位置 #1，仍待核实。");
    } else {
        assert_eq!(out.unwrap().failed, !approve);
        assert_eq!(p.0, usize::from(approve));
        s.apply(
            "end",
            Action::Finish {
                success: approve,
                reason: "checked".into(),
            },
        )
        .unwrap();
        assert_eq!(s.state(), &State::Idle);
        println!("批准={approve}，实际执行={}。", p.0);
    }
}

#[tokio::main]
async fn main() {
    demo(true, false).await;
    demo(false, false).await;
    demo(true, true).await;
}
