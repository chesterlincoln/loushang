//! 比较同一段提问可用的 HTTP 选项。只试本地编码，不读取凭证。
use loushang::ai::{
    CacheRetention, CallError, Catalog, Context, Generation, HttpAdapter, Modality, Model,
    Reasoning, Request, ResolvedReasoning,
};
use std::io::{self, Write};

fn check(model: &Model, generation: Generation) -> Result<ResolvedReasoning, CallError> {
    HttpAdapter::preflight(Request {
        model,
        context: &Context::user("请概括这段说明"),
        generation: &generation,
        streaming: false,
        schema: None,
    })
}

// 默认请求先过检，再每次只改变一个选项，才能把拒因归给这一项。
fn status(model: &Model, generation: Generation) -> Result<&'static str, CallError> {
    match check(model, generation) {
        Ok(_) => Ok("可编码"),
        Err(CallError::Unsupported) => Ok("模型或协议不支持"),
        Err(e) => Err(e),
    }
}

fn reasoning(model: &Model, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let option = |reasoning| {
        status(
            model,
            Generation {
                reasoning,
                ..Default::default()
            },
        )
    };
    writeln!(out, "  关闭推理 {}", option(Reasoning::Disabled)?)?;
    writeln!(out, "  开启推理 {}", option(Reasoning::Enabled)?)?;
    levels(model, out)
}

fn levels(model: &Model, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    match model.capabilities().declared_efforts() {
        None => writeln!(out, "  原生档位未知")?,
        Some([]) => writeln!(out, "  无可调档位")?,
        Some(levels) => {
            for level in levels {
                let g = Generation {
                    reasoning: Reasoning::Effort(level.clone()),
                    ..Default::default()
                };
                writeln!(out, "  {level} {}", status(model, g)?)?;
            }
        }
    }
    Ok(())
}

fn cache(model: &Model, out: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    let key = Generation {
        cache_key: Some("sample".into()),
        ..Default::default()
    };
    writeln!(out, "  缓存键 {}", status(model, key)?)?;
    for (name, retention) in [
        ("短缓存", CacheRetention::Short),
        ("长缓存", CacheRetention::Long),
    ] {
        let g = Generation {
            cache_retention: Some(retention),
            ..Default::default()
        };
        writeln!(out, "  {name} {}", status(model, g)?)?;
    }
    Ok(())
}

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
    writeln!(out, "  默认推理 {:?}", check(model, Generation::default())?)?;
    reasoning(model, out)?;
    cache(model, out)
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
