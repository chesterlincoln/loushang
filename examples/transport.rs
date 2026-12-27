//! 受信宿主离线排查标题生成失败。两组模拟各自独立，均允许一次内部重试。
use loushang::ai::*;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::sync::mpsc;

// 每次调用独享一个内存通道。终局回调不等待读者，也不保存请求正文。
struct Desk(mpsc::Sender<Vec<Transport>>);

#[async_trait::async_trait]
impl Recorder for Desk {
    async fn record(&self, _: Prepared<'_>) -> Result<(), CallError> {
        Ok(())
    }

    fn finished_with_transport(&self, _: Outcome<'_>, attempts: &[Transport]) {
        let _ = self.0.try_send(attempts.to_vec());
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/lab.json"))?;
    let model = catalog.resolve("lab/writer")?;
    let current = Offline::Reporting(AtomicBool::new(false));
    for adapter in [current, Offline::Legacy] {
        let legacy = matches!(adapter, Offline::Legacy);
        let attempts = observe(model, adapter).await?;
        let advice = match attempts.as_slice() {
            [Transport::ConnectFailed, Transport::HttpStatus(503)] if !legacy => {
                "新适配器首次连接失败，第二次收到 HTTP 503。查连接和服务日志。"
            }
            [Transport::Unknown, Transport::Unknown] if legacy => {
                "旧适配器两次传输情况均未知。向服务方核实，不能推断未发送。"
            }
            _ => return Err("模拟产生了意外的传输记录".into()),
        };
        println!("Unavailable，{advice}");
    }
    println!("收件、执行和费用仍需独立核实。请勿据此自动重发。");
    Ok(())
}

async fn observe(
    model: &Model,
    adapter: Offline,
) -> Result<Vec<Transport>, Box<dyn std::error::Error>> {
    let (tx, mut rx) = mpsc::channel(1);
    let mut options = CallOptions::with_adapter(adapter);
    options.max_attempts = 2;
    options.recorder = Some(Arc::new(Desk(tx)));
    match complete(model, Context::user("为馆藏月报拟一个标题"), options).await {
        Err(CallError::Unavailable) => {}
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("模拟应以服务不可用结束".into()),
    }
    Ok(rx.try_recv()?)
}

enum Offline {
    Reporting(AtomicBool),
    Legacy,
}

#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }

    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if let Self::Reporting(already_tried) = self {
            out.report_transport(if already_tried.swap(true, Ordering::Relaxed) {
                Transport::HttpStatus(503)
            } else {
                Transport::ConnectFailed
            });
        }
        Err(CallError::Unavailable)
    }
}
