//! 停止仍在等待文档的任务。使用同一运行信号，不另起循环或转发任务。
use loushang::{
    agent::{self, Control, Exit, Failure, Sample},
    ai::{
        Adapter, CallError, CallOptions, Cancellation, Catalog, Context, Message, Output, Part,
        Reply, Request, Stop, ToolCall,
    },
};
use serde_json::Value;
use std::process::ExitCode;
use tokio::sync::oneshot;

struct Reader {
    stop: Cancellation,
    opened: Option<oneshot::Sender<()>>,
    document: Option<oneshot::Receiver<String>>,
    saved: Option<String>,
}

#[async_trait::async_trait]
impl agent::Host for Reader {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let input = self.document.take().ok_or(Failure::Storage)?;
        self.opened
            .take()
            .ok_or(Failure::Storage)?
            .send(())
            .map_err(|_| Failure::Storage)?;
        // 只有无副作用的文档等待可直接放弃。已开始的写入仍须等待确认。
        let document = tokio::select! {
            biased;
            _ = self.stop.cancelled() => return Err(Failure::Cancelled),
            result = input => result.map_err(|_| Failure::Storage)?,
        };
        let model = Catalog::from_json(include_str!("../data/lab.json"))
            .and_then(|c| c.resolve("lab/writer").cloned())
            .map_err(|_| Failure::Policy)?;
        Ok(Sample {
            model,
            context: Context::user(document),
            options: CallOptions::with_adapter(Offline),
        })
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.saved = Some(reply.text.clone());
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }
}

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, request: Request<'_>) -> Result<Value, CallError> {
        match request.context.messages.as_slice() {
            [Message::User(text)] => Ok(Value::String(text.clone())),
            _ => Err(CallError::InvalidInput),
        }
    }
    async fn send(&self, document: &Value, out: &Output) -> Result<(), CallError> {
        if document != "检查本页" {
            return Err(CallError::InvalidInput);
        }
        out.emit(Part::Text("已收到文档".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let deliver = match (args.next(), args.next()) {
        (None, None) => false,
        (Some(flag), None) if flag == "--deliver" => true,
        _ => {
            eprintln!("用法\nagent_preparation\n可选参数 --deliver");
            return ExitCode::from(2);
        }
    };
    match demonstrate(deliver).await {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}

async fn demonstrate(deliver: bool) -> Result<&'static str, &'static str> {
    let stop = Cancellation::new();
    let (opened, waiting) = oneshot::channel();
    let (mut provider, document) = oneshot::channel();
    let mut reader = Reader {
        stop: stop.clone(),
        opened: Some(opened),
        document: Some(document),
        saved: None,
    };
    let control = async {
        waiting.await.map_err(|_| "尚未开始等待")?;
        if deliver {
            provider
                .send("检查本页".to_owned())
                .map_err(|_| "文档未送达")?;
        } else {
            stop.cancel();
            provider.closed().await;
        }
        Ok::<_, &str>(())
    };
    let task = agent::run(&mut reader, Default::default(), stop.clone());
    let (report, outcome) = tokio::join!(task, control);
    outcome?;
    match (
        deliver,
        report.exit,
        report.turns,
        report.tools,
        reader.saved.as_deref(),
    ) {
        (false, Exit::Failed(Failure::Cancelled), 0, 0, None) => {
            Ok("已停止等待文档。\n未进入采样。")
        }
        (true, Exit::Complete, 1, 0, Some("已收到文档")) => {
            Ok("文档已交给离线模型。\n回复已保存在内存中。")
        }
        _ => Err("实际回执与预期不一致"),
    }
}
