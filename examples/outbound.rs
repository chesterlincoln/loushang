//! 只预览协议选项，不读密钥、不发网络请求、不打印任务内容。
//! OAuth 路线应使用 HttpAdapter::bearer 并由宿主管理令牌。
use loushang::ai::*;
use serde_json::json;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let c = Catalog::builtin()?;
    let mut ctx = Context::user("检查报告");
    ctx.tools.push(Tool {
        name: "read".into(),
        description: "读取报告".into(),
        parameters: json!({"type":"object"}),
    });
    for id in ["anthropic:claude-fable-5-2", "minimax:MiniMax-M3"] {
        let m = c.resolve(id)?;
        let preview = HttpAdapter::api_key(m, "placeholder")?.prepare(Request {
            model: m,
            context: &ctx,
            streaming: true,
            generation: &Generation::default(),
            schema: None,
        })?;
        let enabled = preview["headers"]["anthropic-beta"].is_string();
        println!("{id} 请求细粒度工具流 {enabled}");
    }
    Ok(())
}
