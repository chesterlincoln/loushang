//! 离线演示。编写者提交补充后停止，核对者只读取已确认的新版公告。
mod agent_bulletin;

use async_trait::async_trait;
use loushang::{agent::*, ai::*};
use serde_json::{Value, json};

struct Desk {
    context: Context,
    correction: Option<&'static str>,
    next: Option<&'static str>,
}

impl Desk {
    fn new(role: &str, prompt: &str) -> Self {
        let mut context = Context::user(prompt);
        context.system = Some(role.into());
        Self {
            context,
            correction: None,
            next: None,
        }
    }

    fn confirmed(&self, report: &Report, expected: &str) -> Result<&str, &'static str> {
        let complete = Report {
            turns: 1,
            tools: 0,
            exit: Exit::Complete,
        };
        match self.context.messages.last() {
            Some(Message::Assistant(reply))
                if report == &complete
                    && reply.stop == Stop::Complete
                    && reply.text == expected =>
            {
                Ok(&reply.text)
            }
            _ => Err("请核对当前会话的答复"),
        }
    }
}

#[async_trait]
impl Host for Desk {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::from_json(include_str!("../data/lab.json"))
            .and_then(|c| c.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        Ok(Sample {
            model,
            context: self.context.clone(),
            options: CallOptions::with_adapter(Local),
        })
    }

    async fn commit(&mut self, r: &Reply) -> Result<(), Failure> {
        if !r.calls.is_empty() {
            return Err(Failure::Policy);
        }
        self.context.messages.push(r.clone().into());
        Ok(())
    }

    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }

    async fn accept_input(
        &mut self,
        kind: InputKind,
        cancel: &Cancellation,
    ) -> Result<bool, Failure> {
        // 固定的两个输入槽，独占内存历史。外部并发入队还须核对来源和身份。
        let slot = match kind {
            InputKind::Steering => &mut self.correction,
            InputKind::FollowUp if self.correction.is_some() => return Err(Failure::Policy),
            InputKind::FollowUp => &mut self.next,
            _ => return Ok(false),
        };
        let Some(text) = *slot else { return Ok(false) };
        self.context.messages.push(Message::User(text.into()));
        *slot = None;
        if kind == InputKind::Steering {
            cancel.cancel();
        }
        Ok(true)
    }
}

struct Local;
#[async_trait]
impl Adapter for Local {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        use Message::{Assistant, User};
        let c = request.context;
        let text = match (c.system.as_deref(), c.messages.as_slice()) {
            (Some("编写"), [User(q)]) if q == "写闭馆公告" => "本馆闭馆",
            (Some("编写"), [_, Assistant(a), User(s)])
                if a.text == "本馆闭馆" && s == "仅限周三" =>
            {
                "本馆周三闭馆"
            }
            (Some("核对"), [User(s)]) if s == "本馆周三闭馆" => "已注明周三",
            (Some("编写"), [_, _, _, Assistant(a), User(s)])
                if a.text == "本馆周三闭馆" && s == "拟标题" =>
            {
                "周三闭馆通知"
            }
            _ => return Err(CallError::InvalidInput),
        };
        Ok(json!(text))
    }
    async fn send(&self, data: &Value, out: &Output) -> Result<(), CallError> {
        let text = data.as_str().ok_or(CallError::InvalidInput)?;
        out.emit(Part::Text(text.into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    agent_bulletin::launch("agent_delivery", demonstrate()).await
}

async fn demonstrate() -> Result<(), &'static str> {
    let mut writer = Desk::new("编写", "写闭馆公告");
    writer.next = Some("拟标题");
    writer.correction = Some("仅限周三");
    let mut left = Limits { turns: 3, tools: 0 };
    let stopped = run(&mut writer, left, Cancellation::new()).await;
    let expected = Report {
        turns: 1,
        tools: 0,
        exit: Exit::Failed(Failure::Cancelled),
    };
    if stopped != expected
        || !matches!(writer.context.messages.last(), Some(Message::User(s)) if s == "仅限周三")
        || writer.correction.is_some()
        || writer.next != Some("拟标题")
    {
        return Err("请核对停止记录和队列");
    }
    left.turns -= stopped.turns;
    println!("补充已记入本次会话。\n已停止，标题仍在排队。");

    // 只拨一轮给已提交的补充。核实答复后，仅将获准的公告交给核对者。
    let one = Limits { turns: 1, tools: 0 };
    let revised = run(&mut writer, one, Cancellation::new()).await;
    let notice = writer.confirmed(&revised, "本馆周三闭馆")?;
    left.turns -= revised.turns;
    let mut checker = Desk::new("核对", notice);
    let checked = run(&mut checker, one, Cancellation::new()).await;
    let verdict = checker.confirmed(&checked, "已注明周三")?;
    println!("{notice}。\n核对结果为“{verdict}”。");

    let result = continue_after_reply(&mut writer, left, Cancellation::new()).await;
    let title = writer.confirmed(&result, "周三闭馆通知")?;
    if writer.next.is_some() {
        return Err("请核对后续任务的队列");
    }
    println!("标题为“{title}”。");
    Ok(())
}
