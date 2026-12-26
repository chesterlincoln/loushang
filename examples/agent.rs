//! 离线查询开门时间。添加 --observe 将运行进度交给只读观察者。
use loushang::{
    agent::{self, Control, Failure, Sample},
    ai::*,
};
use serde_json::{Value, json};

struct Desk {
    history: Context,
}
#[async_trait::async_trait]
impl agent::Host for Desk {
    async fn prepare(&mut self, _turn: u16) -> Result<Sample, Failure> {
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
        self.history.messages.push(reply.clone().into());
        if !reply.text.is_empty() {
            println!("{}", reply.text);
        }
        Ok(())
    }
    async fn execute(&mut self, call: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        if call.name != "hours" {
            return Err(Failure::Policy);
        }
        self.history.messages.push(Message::Tool {
            id: call.id.clone(),
            content: "09:00".into(),
            failed: false,
        });
        Ok(Control::Continue)
    }
}

#[tokio::main]
async fn main() {
    let mut history = Context::user("图书馆几点开门？");
    history.tools.push(Tool {
        name: "hours".into(),
        description: "查询开门时间".into(),
        parameters: json!({"type":"object","additionalProperties":false}),
    });
    let mut desk = Desk { history };
    let report = if std::env::args_os().skip(1).any(|arg| arg == "--observe") {
        let (task, reader) = agent::observe(
            &mut desk,
            agent::Limits::default(),
            Cancellation::new(),
            agent::EntryPoint::Run,
        );
        let (report, final_state) = tokio::join!(task, show_progress(reader));
        assert_eq!(
            final_state.phase,
            agent::Phase::Finished(report.exit.clone())
        );
        assert_eq!(
            (final_state.turns, final_state.tools),
            (report.turns, report.tools)
        );
        report
    } else {
        agent::run(&mut desk, agent::Limits::default(), Cancellation::new()).await
    };
    assert_eq!(
        report,
        agent::Report {
            turns: 2,
            tools: 1,
            exit: agent::Exit::Complete
        }
    );
    assert!(
        matches!(desk.history.messages.last(),Some(Message::Assistant(r)) if r.text=="图书馆 09:00 开门。")
    );
    println!("{report:?}");
}

async fn show_progress(mut reader: agent::RunMonitor) -> agent::Progress {
    let mut expected = 0;
    while let Some(item) = reader.next().await {
        if item.sequence < expected {
            continue; // 快照已经包含这个阶段。
        }
        if item.sequence > expected {
            let latest = reader.snapshot();
            println!("部分通知已过期，当前状态 {latest:?}");
            expected = latest.sequence + 1;
            continue;
        }
        expected = item.sequence + 1;
        println!("#{} {:?}", item.sequence, item.phase);
    }
    reader.snapshot()
}

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, r: Request<'_>) -> Result<Value, CallError> {
        Ok(match r.context.messages.last() {
            Some(Message::Tool { content, .. }) => json!(content),
            _ => Value::Null,
        })
    }
    async fn send(&self, prepared: &Value, out: &Output) -> Result<(), CallError> {
        if let Some(time) = prepared.as_str() {
            out.emit(Part::Text(format!("图书馆 {time} 开门。")))
                .await?;
            out.emit(Part::End(Stop::Complete)).await
        } else {
            out.emit(Part::ToolStart {
                index: 0,
                id: "open".into(),
                name: "hours".into(),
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
}
