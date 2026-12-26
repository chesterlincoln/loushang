//! 只演示绑定与离线检查。真实调用先由宿主核实账号与目标。
//! 克隆 CallOptions 会共享适配器和关联号。每个新任务重新绑定。
use loushang::ai::*;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog
        .models()
        .find(|m| m.id().provider() == "openai" && m.id().endpoint() == "coding-responses")
        .ok_or("缺少授权路线")?;
    let adapter = HttpAdapter::bearer_with_account(model, "sample-token", "sample-account")?
        .with_request_id("sample-01")?;
    adapter.prepare(Request {
        model,
        context: &Context::user("检查报告"),
        generation: &Generation::default(),
        streaming: true,
        schema: None,
    })?;
    println!("已离线检查 {}。尚未发送请求。", model.id());
    let _options = CallOptions::with_adapter(adapter);
    Ok(())
}
