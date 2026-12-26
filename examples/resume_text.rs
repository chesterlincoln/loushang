//! 仅在宿主确认这一段允许发往目标模型后，恢复上次助手的可见摘录。
use loushang::ai::{Adapter, Catalog, Context, Generation, HttpAdapter, Message, Request};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("dashscope/qwen4-max")?;
    let mut ctx = Context::user("回归测试应先检查什么？");
    ctx.messages
        .push(Message::AssistantText("先在原版本复现。".into()));
    ctx.messages
        .push(Message::User("如何保存复现证据？".into()));

    let adapter = HttpAdapter::api_key(model, "preview-only")?;
    adapter.prepare(Request {
        model,
        context: &ctx,
        generation: &Generation::default(),
        streaming: false,
        schema: None,
    })?;
    println!(
        "{} 已离线准备 {} 条消息，含一条授权摘录，尚未发送",
        model.id(),
        ctx.messages.len()
    );
    Ok(())
}
