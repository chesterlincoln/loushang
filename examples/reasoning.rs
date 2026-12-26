//! 查看模型声明的原生推理档和本次控制的解析结果，无需凭证。
use loushang::ai::{CallError, Catalog, Reasoning};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    for name in [
        "dashscope/qwen4-max",
        "moonshot/kimi-k3.1-pro",
        "minimax/MiniMax-M3",
    ] {
        let model = catalog.resolve(name)?;
        let caps = model.capabilities();
        println!(
            "{} · 默认 {:?}",
            model.id(),
            model.resolve_reasoning(&Reasoning::Default)?
        );
        match caps.declared_efforts() {
            None => println!("没有提供等级信息"),
            Some([]) => println!("未提供可调等级"),
            Some(levels) => println!("原生选项 {}", levels.join(", ")),
        }
        match model.resolve_reasoning(&Reasoning::Disabled) {
            Ok(_) => println!("目录允许关闭，发送前还需核实协议支持"),
            Err(CallError::Unsupported) => println!("不提供关闭选项"),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
