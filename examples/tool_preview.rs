//! 从允许调用的工具里明确选择一个。这里只检查报文，不授予执行权限。
use loushang::ai::{
    Adapter, CallError, Catalog, Context, Generation, HttpAdapter, Request, Tool, ToolChoice,
};
use serde_json::json;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("dashscope/qwen4-max")?;
    let adapter = HttpAdapter::api_key(model, "preview-only")?;
    let mut context = Context::user("检查变更涉及哪些文件");
    context.tools.push(Tool {
        name: "list_changes".into(),
        description: "列出当前工作区改动".into(),
        parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
    });
    let preview = |context: &Context| {
        adapter.prepare(Request {
            model,
            context,
            generation: &Generation {
                tool_choice: ToolChoice::Named("list_changes".into()),
                ..Default::default()
            },
            streaming: false,
            schema: None,
        })
    };
    preview(&context)?;
    println!("可以准备指定工具的请求");
    context.tools.clear();
    match preview(&context) {
        Err(CallError::InvalidInput) => println!("工具已撤回，请重新选择"),
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("不应接受已撤回的工具".into()),
    }
    Ok(())
}
