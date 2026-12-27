//! 不带参数列出内置模型，或提供一个完整标识或简写。
use loushang::ai::{Catalog, CatalogError, Model};
use std::io::{self, Write};
use std::process::ExitCode;

fn show(out: &mut impl Write, model: &Model) -> io::Result<()> {
    let c = model.capabilities();
    writeln!(out, "{}  {}", model.id(), model.display_name())?;
    writeln!(out, "  {}  上下文 {}", model.protocol(), c.context_window)?;
    writeln!(
        out,
        "  声明能力  流式 {}  工具 {}  结构化输出 {}",
        c.stream, c.tool_use, c.structured_output
    )
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let choice = args.next();
    if args.next().is_some() {
        return Err("一次只查一个标识，不带参数可列出全部模型".into());
    }
    let catalog = Catalog::builtin()?;
    let mut out = io::stdout().lock();
    let Some(choice) = choice else {
        for model in catalog.models() {
            show(&mut out, model)?;
        }
        return Ok(());
    };
    let selector = choice.to_str().ok_or(CatalogError::InvalidSelector)?;
    match catalog.resolve(selector) {
        Ok(model) => show(&mut out, model)?,
        Err(CatalogError::Ambiguous(ids)) => {
            let mut err = io::stderr().lock();
            writeln!(err, "存在多个端点，请从下列完整标识中选择一个重试")?;
            for id in ids {
                show(&mut err, catalog.get(&id)?)?;
            }
            return Err("未选择模型".into());
        }
        Err(error) => return Err(error.into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "{error}");
            ExitCode::FAILURE
        }
    }
}
