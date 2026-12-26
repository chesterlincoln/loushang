// 离线核对开馆公告。检查仍在进行时补充要求，终态到达后再给出结论。
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};
use tokio::sync::watch;

#[derive(Default, Clone, Copy)]
struct Status {
    note: bool,
    outcome: Option<Outcome>,
}
#[derive(Clone, Copy)]
enum Outcome {
    Checked,
    Lost,
}
struct Desk {
    inbox: watch::Receiver<Status>,
    log: Context,
    used: bool,
    pending: bool,
    cleanup: bool,
    noted: bool,
    unresolved: Option<Report>,
}

#[async_trait::async_trait]
impl PendingWork for Desk {
    async fn wait(&mut self, cancel: &Cancellation) -> Result<(), Failure> {
        if self.cleanup && !self.pending {
            // 已传达失联。资源仍未核清，不能再等第二次终态。
            return Err(Failure::Unresolved);
        }
        // wait_for 先核对当前值，登记前到达的输入也能唤醒。
        tokio::select! {
            _=cancel.cancelled()=>Err(Failure::Cancelled),
            result=self.inbox.wait_for(|s|s.outcome.is_some() || s.note && !self.noted)=>
                result.map(|_|()).map_err(|_|Failure::Unresolved),
        }
    }
    async fn settle(&mut self, proposed: &Report, _: &Cancellation) -> Result<(), Failure> {
        // 只读替身无法证明执行端的回收。保留原原因和未决记录，拒绝宣告成功。
        self.unresolved = Some(proposed.clone());
        Err(Failure::Unresolved)
    }
}

#[async_trait::async_trait]
impl Host for Desk {
    fn pending_work(&mut self) -> Option<&mut dyn PendingWork> {
        if self.pending || self.cleanup {
            Some(self)
        } else {
            None
        }
    }
    async fn accept_input(&mut self, k: InputKind, _: &Cancellation) -> Result<bool, Failure> {
        let state = *self.inbox.borrow();
        match k {
            InputKind::Mailbox if self.pending => {
                let notice = match state.outcome {
                    None => return Ok(false),
                    Some(Outcome::Checked) => "检查 7 确认周一九点开馆",
                    Some(Outcome::Lost) => "检查 7 已失联",
                };
                self.log.messages.push(Message::User(notice.into()));
                self.pending = false;
                self.cleanup = matches!(state.outcome, Some(Outcome::Lost));
            }
            InputKind::Steering if !self.noted && state.note => {
                self.log.messages.push(Message::User("请注明星期".into()));
                self.noted = true;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .map_err(|_| Failure::Policy)?
            .resolve("deepseek:deepseek-v4-pro")
            .map_err(|_| Failure::Policy)?
            .clone();
        Ok(Sample {
            model,
            context: self.log.clone(),
            options: CallOptions::with_adapter(Local),
        })
    }
    async fn commit(&mut self, r: &Reply) -> Result<(), Failure> {
        if !r.calls.is_empty() {
            if self.used || r.calls.len() != 1 {
                return Err(Failure::Duplicate);
            }
            self.used = true;
        }
        self.log.messages.push(r.clone().into());
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        if call.name != "check" {
            return Err(Failure::Policy);
        }
        self.cleanup = true;
        self.pending = true;
        self.log.messages.push(Message::Tool {
            id: call.id.clone(),
            content: "检查 7 进行中".into(),
            failed: false,
        });
        Ok(Control::Continue)
    }
}

#[tokio::main]
async fn main() {
    notice(Outcome::Checked).await;
    notice(Outcome::Lost).await;
}
async fn notice(outcome: Outcome) {
    let (tx, inbox) = watch::channel(Status::default());
    let mut log = Context::user("核对公告的开馆时间");
    log.tools.push(Tool {
        name: "check".into(),
        description: "检查公告来源".into(),
        parameters: json!({"type":"object","additionalProperties":false}),
    });
    let mut desk = Desk {
        inbox,
        log,
        pending: false,
        cleanup: false,
        noted: false,
        used: false,
        unresolved: None,
    };
    let (driver, mut reader) = observe(
        &mut desk,
        Limits { turns: 5, tools: 1 },
        Cancellation::new(),
        EntryPoint::Run,
    );
    // 用观察时点安排离线输入。真实输入和执行结果来自独立的会话端口。
    let (report, ()) = tokio::join!(driver, async {
        while let Some(p) = reader.next().await {
            if p.phase == Phase::Waiting {
                match p.turns {
                    2 => tx.send_modify(|s| s.note = true),
                    3 => tx.send_modify(|s| s.outcome = Some(outcome)),
                    4 if matches!(outcome, Outcome::Lost) => {}
                    _ => panic!("unexpected wait"),
                }
            }
        }
    });
    if matches!(outcome, Outcome::Lost) {
        assert_eq!(
            report,
            Report {
                turns: 4,
                tools: 1,
                exit: Exit::Failed(Failure::Unresolved)
            }
        );
        assert!(!desk.pending && desk.cleanup);
        assert_eq!(desk.unresolved, Some(report));
        println!("检查失联，保留清理责任，暂不发布公告。");
        return;
    }
    assert_eq!(
        report,
        Report {
            turns: 4,
            tools: 1,
            exit: Exit::Complete
        }
    );
    assert!(desk.noted && !desk.pending && !desk.cleanup && desk.unresolved.is_none());
    let Some(Message::Assistant(answer)) = desk.log.messages.last() else {
        panic!("缺少公告")
    };
    assert_eq!(answer.text, "周一九点开馆");
    println!("{}，四次采样，一次工具交付。", answer.text);
}

struct Local;
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        match r.context.messages.last() {
            Some(Message::User(s)) if s == "核对公告的开馆时间" => Ok(Value::Null),
            Some(Message::Tool { content, .. }) if content == "检查 7 进行中" => {
                Ok(json!("正在核实时间"))
            }
            Some(Message::User(s)) if s == "请注明星期" => Ok(json!("会注明星期")),
            Some(Message::User(s)) if s == "检查 7 确认周一九点开馆" => {
                Ok(json!("周一九点开馆"))
            }
            Some(Message::User(s)) if s == "检查 7 已失联" => Ok(json!("无法确认，暂不发布")),
            _ => Err(CallError::Unavailable),
        }
    }
    async fn send(&self, v: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(text) = v.as_str() {
            out.emit(Part::Text(text.into())).await?;
            return out.emit(Part::End(Stop::Complete)).await;
        }
        out.emit(Part::ToolStart {
            index: 0,
            id: "lookup".into(),
            name: "check".into(),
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
