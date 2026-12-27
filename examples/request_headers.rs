//! 两个已分别获准的合成账号，离线比较公开预览。真实令牌不得写入源码。
use loushang::ai::*;

fn authorized_request(
    model: &Model,
    token: &str,
    account: &str,
    request_id: &str,
) -> Result<HttpAdapter, CallError> {
    HttpAdapter::bearer_with_account(model, token, account)?.with_request_id(request_id)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog
        .models()
        .find(|m| m.id().provider() == "openai" && m.id().endpoint() == "coding-responses")
        .ok_or("缺少授权路线")?;
    let first = authorized_request(model, "token-a", "account-a", "report-1")?;
    // 即使模型相同，也要先核实新账号、目的地和获准内容，再重新构造适配器。
    let second = authorized_request(model, "token-b", "account-b", "report-2")?;

    // 两个账号均允许使用这条公开问题。没有转移任何旧历史。
    let preview = |adapter: &HttpAdapter| {
        adapter.prepare(Request {
            model,
            context: &Context::user("检查报告"),
            generation: &Generation::default(),
            streaming: true,
            schema: None,
        })
    };
    if preview(&first)? != preview(&second)? {
        return Err("同一公开问题的预览意外改变".into());
    }
    println!(
        "{} 的两份预览相同，仍需分别核实账号。未发送请求。",
        model.id()
    );
    // 克隆旧选项会沿用旧账号及关联号。
    let _new_options = CallOptions::with_adapter(second);
    Ok(())
}
