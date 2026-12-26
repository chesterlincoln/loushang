//! 离线编写与核对公告。各用自己的历史、工具、预算和取消信号。
use loushang::{
    agent::{self, Control, Exit, Failure, InputKind, Limits, Report, Sample},
    ai::*,
};
use serde_json::{Value, json};
use std::collections::HashSet;

struct Desk {
    history: Context,
    pending: Option<String>,
    used: HashSet<String>,
}

impl Desk {
    fn new(prompt: &str, tool: &str) -> Self {
        let mut history = Context::user(prompt);
        history.tools.push(Tool {
            name: tool.into(),
            description: "查询本角色可读的一条记录".into(),
            parameters: json!({"type":"object","additionalProperties": false}),
        });
        Self {
            history,
            pending: None,
            used: HashSet::new(),
        }
    }
}

#[async_trait::async_trait]
impl agent::Host for Desk {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .map_err(|_| Failure::Policy)?
            .resolve("deepseek:deepseek-v4-pro")
            .map_err(|_| Failure::Policy)?
            .clone();
        Ok(Sample {
            model,
            context: self.history.clone(),
            options: CallOptions::with_adapter(Offline),
        })
    }

    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        // 独占内存会话。持久宿主应在同一事务中核验 ID、保留收据并提交回复。
        if reply.calls.iter().any(|c| self.used.contains(&c.id)) {
            return Err(Failure::Duplicate);
        }
        self.used.extend(reply.calls.iter().map(|c| c.id.clone()));
        self.history.messages.push(reply.clone().into());
        Ok(())
    }

    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        if self.history.tools[0].name != call.name {
            return Err(Failure::Policy);
        }
        let result = match call.name.as_str() {
            "schedule" => {
                // 模拟查询时收到补充指令。
                self.pending = Some("注明周一".into());
                "09:00"
            }
            "notice" => "周一 09:00",
            _ => return Err(Failure::Policy),
        };
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: result.into(),
            failed: false,
        });
        Ok(Control::Continue)
    }

    async fn accept_input(
        &mut self,
        kind: InputKind,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        if kind == InputKind::Steering
            && let Some(text) = &self.pending
        {
            self.history.messages.push(Message::User(text.clone()));
            self.pending = None; // 只有确认提交后才能移除。
            cancel.cancel(); // 模拟提交补充后停止，已提交输入仍在。
            return Ok(true);
        }
        Ok(false)
    }
}

#[tokio::main]
async fn main() {
    let mut author = Desk::new("写开馆公告", "schedule");
    let mut left = Limits { turns: 2, tools: 1 };
    let first = agent::run(&mut author, left, Cancellation::new()).await;
    assert_eq!(
        first,
        Report {
            turns: 1,
            tools: 1,
            exit: Exit::Failed(Failure::Cancelled)
        }
    );
    assert!(matches!(author.history.messages.last(), Some(Message::User(s)) if s == "注明周一"));
    assert!(author.pending.is_none());
    assert!(author.used.contains("query"));
    left.turns -= first.turns;
    left.tools -= first.tools;
    let resumed = agent::run(&mut author, left, Cancellation::new()).await;
    assert_eq!(
        resumed,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Complete
        }
    );
    let Some(Message::Assistant(draft)) = author.history.messages.last() else {
        panic!("缺公告")
    };
    assert_eq!(draft.text, "周一 09:00 开馆");

    // 只转交获准核对的公告正文。独立会话可以使用相同的模型调用 ID。
    let mut reviewer = Desk::new(&draft.text, "notice");
    let result = agent::run(
        &mut reviewer,
        Limits { turns: 2, tools: 1 },
        Cancellation::new(),
    )
    .await;
    assert_eq!(
        result,
        Report {
            turns: 2,
            tools: 1,
            exit: Exit::Complete
        }
    );
    assert!(
        matches!(reviewer.history.messages.last(), Some(Message::Assistant(r)) if r.text=="公告与记录相符")
    );
    assert!(reviewer.used.contains("query"));
    println!("{}，公告与记录相符", draft.text);
}

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, req: Request<'_>) -> Result<Value, CallError> {
        match req.context.messages.as_slice() {
            [Message::User(_)] => Ok(json!({"tool":req.context.tools[0].name})),
            [_, _, Message::Tool { content, .. }, Message::User(note)] if note == "注明周一" => {
                Ok(json!(format!("周一 {content} 开馆")))
            }
            [Message::User(text), _, Message::Tool { content, .. }]
                if text == &format!("{content} 开馆") =>
            {
                Ok(json!("公告与记录相符"))
            }
            _ => Err(CallError::Unavailable),
        }
    }

    async fn send(&self, value: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(text) = value.as_str() {
            out.emit(Part::Text(text.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        let name = value["tool"].as_str().ok_or(CallError::Unavailable)?;
        out.emit(Part::ToolStart {
            index: 0,
            id: "query".into(),
            name: name.into(),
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
