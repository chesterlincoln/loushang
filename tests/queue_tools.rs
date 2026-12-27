//! 运行一次双工具批，核对两类要求的受理、核销和模型可见顺序。
use loushang::{
    agent::{Exit, Failure},
    ai::{self, CallError, Message, Part},
    harness::{
        Action, Binding, Entry, SessionDirectory,
        governance::*,
        inputs::{self, Change, Lane},
    },
};
use serde_json::{Value, json};
use std::{
    os::unix::fs::PermissionsExt,
    sync::{Arc, Mutex},
    time::Duration,
};

struct Stock;
#[async_trait::async_trait]
impl Product for Stock {
    fn instructions(&self) -> String {
        "核两处库存".into()
    }
    fn revision(&self) -> String {
        "inventory-v1".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![ai::Tool {
            name: "lookup".into(),
            description: self.instructions(),
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        }]
    }
    fn inspect(&self, call: &ai::ToolCall) -> Request {
        Request::Observed(Outcome {
            content: format!("{}有货", call.id),
            failed: false,
        })
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        Err(Failure::Policy)
    }
}

#[derive(Default, Clone)]
struct Counter(Arc<Mutex<Vec<Entry>>>);
#[async_trait::async_trait]
impl Interaction for Counter {
    fn committed(&mut self, entry: &Entry) {
        self.0.lock().unwrap().push(entry.clone());
    }
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        Some(false)
    }
}

#[derive(Default, Clone)]
struct Model(Arc<Mutex<Vec<Value>>>);
#[async_trait::async_trait]
impl ai::Adapter for Model {
    fn prepare(&self, input: ai::Request<'_>) -> Result<Value, CallError> {
        input
            .context
            .messages
            .iter()
            .map(|m| match m {
                Message::User(text) => Ok(json!(["user", text])),
                Message::Assistant(reply) => Ok(json!([
                    "assistant",
                    reply.text,
                    reply.calls.iter().map(|c| &c.id).collect::<Vec<_>>()
                ])),
                Message::Tool {
                    id,
                    content,
                    failed: false,
                } => Ok(json!(["tool", id, content])),
                _ => Err(CallError::InvalidInput),
            })
            .collect()
    }
    async fn send(&self, body: &Value, out: &ai::Output) -> Result<(), CallError> {
        self.0.lock().unwrap().push(body.clone());
        if body == &json!([["user", "盘点"]]) {
            for (index, id) in (0u32..).zip(["east", "west"]) {
                out.emit(Part::ToolStart {
                    index,
                    id: id.into(),
                    name: "lookup".into(),
                })
                .await?;
                out.emit(Part::Arguments {
                    index,
                    fragment: "{}".into(),
                })
                .await?;
            }
            out.emit(Part::End(ai::Stop::ToolUse)).await
        } else {
            out.emit(Part::Text("完成".into())).await?;
            out.emit(Part::End(ai::Stop::Complete)).await
        }
    }
}

fn request(text: &str, lane: Lane) -> inputs::Request {
    inputs::Request {
        id: format!("{lane:?}"),
        operator: "editor".into(),
        change: Change::Submit {
            lane,
            text: text.into(),
            configuration: "local".into(),
        },
    }
}

#[tokio::test]
async fn both_tools_before_steering_and_complete_before_follow_up() {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "count".into(),
        product: "stock".into(),
        workspace: "local".into(),
        model: model.id().to_string(),
    };
    let queue = inputs::create_first_with_inputs(
        &SessionDirectory::scan(root.path()).unwrap(),
        &binding,
        "first",
        "盘点",
        |_| true,
        |_| Ok(()),
    )
    .unwrap();
    let sender = Model::default();
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(sender.clone());
    turn.options.max_attempts = 1;
    turn.limits.tools = 2;
    let mut ui = Counter::default();
    let seen = ui.clone();
    let follow = request("汇总", Lane::FollowUp);
    let steer = request("按件", Lane::Steering);
    let mut pending = true;
    let mut picked = Vec::new();
    let (report, view) = queue
        .drive(
            &mut Stock,
            &mut ui,
            Duration::from_secs(1),
            turn,
            |inbox| {
                if pending {
                    let facts = seen.0.lock().unwrap();
                    assert_eq!(
                        facts.iter().map(|e| e.sequence).collect::<Vec<_>>(),
                        [2, 3, 4]
                    );
                    assert!(matches!(facts[1].action, Action::Observe { .. }));
                    assert!(matches!(facts[2].action, Action::Observe { .. }));
                    assert_eq!(inbox.change(follow.clone()).unwrap().position, 1);
                    assert_eq!(inbox.change(steer.clone()).unwrap().position, 2);
                    pending = false;
                }
                Ok(())
            },
            |r| {
                assert_eq!(r.leaf, 4);
                assert_eq!(r.turn, Some(1));
                picked.push(r.position);
                Ok(())
            },
        )
        .await
        .unwrap();
    assert_eq!(report.exit, Exit::Complete);
    assert_eq!(picked, [2, 1]);
    assert_eq!(
        view.committed()
            .map(|(n, r)| (n, r.position))
            .collect::<Vec<_>>(),
        [(5, 2), (7, 1)]
    );
    assert_eq!(view.leaf(), 9);
    let expected = json!([
        ["user", "盘点"],
        ["assistant", "", ["east", "west"]],
        ["tool", "east", "east有货"],
        ["tool", "west", "west有货"],
        ["user", "按件"],
        ["assistant", "完成", []],
        ["user", "汇总"]
    ]);
    let all = expected.as_array().unwrap();
    assert_eq!(
        *sender.0.lock().unwrap(),
        [json!(all[..1]), json!(all[..5]), expected]
    );
    assert_eq!(
        ui.0.lock()
            .unwrap()
            .iter()
            .map(|e| e.sequence)
            .collect::<Vec<_>>(),
        (2..=9).collect::<Vec<_>>()
    );
}

#[path = "queue_tools/metered.rs"]
mod metered;
