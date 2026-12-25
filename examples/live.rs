//! Explicit, billable check with a fixed synthetic prompt. No files are read.
use loushang::ai::{self, CallOptions, Catalog, Context, Event, Stop};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let Some(id) = std::env::args().nth(1) else {
        println!("未发送请求。传入内置模型的完整 ID 才会连接真实服务并产生费用。");
        return Ok(());
    };
    let catalog = Catalog::builtin()?;
    let model = catalog.get(&id.parse()?)?;
    let mut options = CallOptions::default();
    options.generation.max_output_tokens = Some(1024);
    let mut answer = ai::stream(
        model,
        Context::user("Only output the two letters OK."),
        options,
    )
    .await?;
    let mut text = String::new();
    while let Some(event) = answer.next().await {
        if let Event::Text(chunk) = event {
            text.push_str(&chunk);
        }
    }
    let reply = answer.finish().await?;
    if reply.stop != Stop::Complete || text != reply.text || text.trim() != "OK" {
        return Err(ai::CallError::InvalidOutput.into());
    }
    println!(
        "{} 已验证文本与流一致，输出用量 {:?}",
        model.id(),
        reply.usage.output
    );
    Ok(())
}
