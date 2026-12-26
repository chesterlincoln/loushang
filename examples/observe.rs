//! A separate status view needs no access to prompts or output.
use loushang::ai::*;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
fn display(s: &CallSnapshot) {
    if let Some(plan) = s.retry() {
        println!(
            "计划等待 {:?} 后进行第 {} 次尝试",
            plan.delay, plan.next_attempt
        );
    }
    println!(
        "尝试 {}/{}，阶段 {:?}，跟踪丢失 {} 条",
        s.attempt, s.max_attempts, s.stage, s.dropped_traces
    );
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let c = Catalog::from_json(include_str!("../data/lab.json"))?;
    let m = c.resolve("lab/writer")?;
    let mut options = CallOptions::with_adapter(Local(AtomicBool::new(true)));
    options.max_attempts = 2;
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    options.trace = Some(tx);
    let mut r = stream(m, Context::user("生成摘要"), options).await?;
    let view = r.monitor();
    let mut last = None;
    loop {
        tokio::select! {
            Some(_) = rx.recv() => {
                let snapshot = view.snapshot();
                if last.as_ref() != Some(&snapshot) {
                    display(&snapshot);
                    last = Some(snapshot);
                }
            }
            event=r.next()=>if event.is_none(){break;}
        }
    }
    let reply = r.finish().await;
    display(&view.snapshot());
    println!("已确认的回答长度为 {} 个字符", reply?.text.chars().count());
    Ok(())
}
struct Local(AtomicBool);
#[async_trait::async_trait]
impl Adapter for Local {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        if self.0.swap(false, Ordering::Relaxed) {
            return Err(CallError::Unavailable);
        }
        out.emit(Part::Text("这是一段离线示例摘要。".into()))
            .await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
