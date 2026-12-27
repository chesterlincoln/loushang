//! 比较同一段提问可用的 HTTP 选项。只试本地编码，不读取凭证。
use loushang::ai::{
    CacheRetention, CallError, Catalog, Context, Generation, HttpAdapter, Modality, Model,
    Reasoning, Request,
};
use std::io::{self, Write};

fn compare(model: &Model, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let c = model.capabilities();
    writeln!(out, "{} · {:?}", model.id(), model.protocol())?;
    writeln!(
        out,
        "  上下文窗口 {}，SDK 输出参数数值上限 {}",
        c.context_window,
        c.max_tokens.unwrap_or(c.context_window)
    )?;
    writeln!(
        out,
        "  用户图像 {}，附件 {}，温度可调 {}",
        c.input.contains(&Modality::Image),
        c.attachment,
        c.temperature
    )?;
    let context = Context::user("请概括这段说明");
    let check = |g: &Generation| {
        HttpAdapter::preflight(Request {
            model,
            context: &context,
            generation: g,
            streaming: false,
            schema: None,
        })
    };
    // 默认请求先过检，再每次只改变一个选项，才能把拒因归给这一项。
    writeln!(out, "  默认推理 {:?}", check(&Generation::default())?)?;
    let status = |g: Generation| match check(&g) {
        Ok(_) => Ok("可编码"),
        Err(CallError::Unsupported) => Ok("模型或协议不支持"),
        Err(e) => Err(e),
    };
    let reasoning = |choice| {
        status(Generation {
            reasoning: choice,
            ..Default::default()
        })
    };
    writeln!(out, "  关闭推理 {}", reasoning(Reasoning::Disabled)?)?;
    writeln!(out, "  开启推理 {}", reasoning(Reasoning::Enabled)?)?;
    match c.declared_efforts() {
        None => writeln!(out, "  原生档位未知")?,
        Some([]) => writeln!(out, "  无可调档位")?,
        Some(levels) => {
            for level in levels {
                let available = reasoning(Reasoning::Effort(level.clone()))?;
                writeln!(out, "  {level} {available}")?;
            }
        }
    }
    let key = status(Generation {
        cache_key: Some("sample".into()),
        ..Default::default()
    })?;
    let cache = |retention| {
        status(Generation {
            cache_retention: Some(retention),
            ..Default::default()
        })
    };
    writeln!(out, "  缓存键 {key}")?;
    writeln!(out, "  短缓存 {}", cache(CacheRetention::Short)?)?;
    writeln!(out, "  长缓存 {}", cache(CacheRetention::Long)?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?;
    let mut out = io::stdout().lock();
    for id in [
        "dashscope/qwen4-max",
        "dashscope/qwen3.7-plus",
        "minimax/MiniMax-M3",
        "deepseek/deepseek-v4-pro",
    ] {
        compare(catalog.resolve(id)?, &mut out)?;
    }
    out.flush()?;
    Ok(())
}
