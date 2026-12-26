//! A review host withdraws one draft without cancelling its other runs.
//! This ends the current run. Start a new run with a fresh request token to resume.
use loushang::{
    agent::{self, Control, Exit, Failure, Sample},
    ai::*,
};
use serde_json::Value;

struct Review {
    request: Cancellation,
    saved: Option<String>,
}

#[async_trait::async_trait]
impl agent::Host for Review {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let model = Catalog::builtin()
            .map_err(|_| Failure::Policy)?
            .resolve("deepseek:deepseek-v4-pro")
            .map_err(|_| Failure::Policy)?
            .clone();
        let mut options = CallOptions::with_adapter(Preview);
        options.cancellation = self.request.clone();
        Ok(Sample {
            model,
            context: Context::user("列出风险"),
            options,
        })
    }
    fn display(&mut self, event: Event) {
        if let Event::Text(text) = event {
            println!("预览 {text}");
            self.request.cancel();
        }
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.saved = Some(reply.text.clone());
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }
}

#[tokio::main]
async fn main() {
    let run = Cancellation::new();
    let mut review = Review {
        request: Cancellation::new(),
        saved: None,
    };
    let report = agent::run(&mut review, Default::default(), run.clone()).await;
    assert_eq!(report.exit, Exit::Failed(Failure::Cancelled));
    assert!(review.saved.is_none() && !run.is_cancelled());
    println!("已撤回草稿。后续请求使用新的取消信号。");
}

struct Preview;
#[async_trait::async_trait]
impl Adapter for Preview {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("初稿".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}
