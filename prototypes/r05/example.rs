//! 合成报告。离线适配器只回答固定内容，不连接服务。
#[path = "../prototypes/r05/fixture.rs"]
mod fixture;
use fixture::*;
use loushang::ai::*;
use std::io::{self, Write};
use std::sync::Arc;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut output = io::stdout().lock();
    for protocol in [
        "openai-completions",
        "openai-responses",
        "anthropic-messages",
    ] {
        let model = binding(protocol, true)?;
        let options = CallOptions::with_adapter(Local {
            body: Arc::default(),
            text: r#"{"passed":false}"#,
            stop: Stop::Complete,
        });
        let report = complete_structured(
            &model,
            Context::user("这次检查通过了吗？"),
            schema(),
            options,
        )
        .await?;
        let passed = report.value["passed"].as_bool().ok_or("缺少检查结论")?;
        writeln!(
            output,
            "{protocol} 离线报告 {}，请核对实际检查记录",
            if passed { "通过" } else { "未通过" }
        )?;
    }
    Ok(output.flush()?)
}
