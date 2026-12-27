//! 模拟第一次繁忙，第二次记录被拒。调用方只发起一次请求。
use loushang::ai::*;
use serde_json::Value;
use std::{
    io::{self, Write},
    sync::Arc,
};
use tokio::sync::mpsc;

struct Busy;
#[async_trait::async_trait]
impl Adapter for Busy {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.report_transport(Transport::HttpStatus(503));
        Err(CallError::Unavailable)
    }
}

struct Desk(mpsc::Sender<(String, Vec<Transport>)>);
#[async_trait::async_trait]
impl Recorder for Desk {
    async fn record(&self, p: Prepared<'_>) -> Result<(), CallError> {
        if p.attempt == 1 {
            Ok(())
        } else {
            Err(CallError::Recording)
        }
    }
    fn finished_with_transport(&self, o: Outcome<'_>, facts: &[Transport]) {
        let _ = self.0.try_send((o.call_id.to_owned(), facts.to_vec()));
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    check_attempts().await?;
    display()?;
    Ok(())
}

async fn check_attempts() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    let (tx, mut rx) = mpsc::channel(1);
    let mut options = CallOptions::with_adapter(Busy);
    options.max_attempts = 2;
    options.recorder = Some(Arc::new(Desk(tx)));
    let reply = stream(model, Context::user("生成标题"), options).await?;
    let observer = reply.monitor();
    if reply.finish().await.err() != Some(CallError::Recording) {
        return Err("模拟调用结果不符".into());
    }
    let end = observer.snapshot();
    let observation = rx.try_recv()?;
    validate(end, observation)
}

fn validate(
    end: CallSnapshot,
    (id, facts): (String, Vec<Transport>),
) -> Result<(), Box<dyn std::error::Error>> {
    if id != end.call_id
        || end.attempt != 2
        || facts != [Transport::HttpStatus(503), Transport::Unknown]
    {
        return Err("尝试记录不完整，请核对原调用".into());
    }
    Ok(())
}

fn display() -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "本地模拟，首次收到 503。")?;
    writeln!(out, "第二次记录失败，未进入发送。")?;
    writeln!(out, "请核对记录与服务回执，勿自动重发。")?;
    out.flush()
}
