//! Inspect request field names before allowing a call. No network access.
use loushang::ai::{self, Adapter, Catalog, Context, Generation, HttpAdapter, Request};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("离线预览，未发送请求");
    let catalog = Catalog::builtin()?;
    let context = Context::user("请介绍你自己");
    for id in [
        "deepseek:deepseek-v4-pro",
        "dashscope:qwen4-max",
        "minimax:MiniMax-M3",
    ] {
        let model = catalog.resolve(id)?;
        let transport = HttpAdapter::api_key(model, "preview-only")?;
        let request = transport.prepare(Request {
            model,
            context: &context,
            streaming: true,
            generation: &Generation::default(),
            schema: None,
        })?;
        let fields = request["body"].as_object().ok_or(ai::CallError::Protocol)?;
        println!(
            "{} · {} · {}",
            model.protocol(),
            model.id(),
            fields.keys().cloned().collect::<Vec<_>>().join(", ")
        );
    }
    Ok(())
}
