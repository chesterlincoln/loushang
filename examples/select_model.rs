//! 不带参数列出内置模型，或提供一个完整标识或简写。
//! 本示例不保存选择。输出可能中断，须检查退出状态是否为 0。
use loushang::ai::{Catalog, CatalogError, Model, ModelId};
use std::error::Error;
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

fn parse_args() -> Result<Option<String>, Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let Some(choice) = args.next() else {
        return Ok(None);
    };
    if args.next().is_some() {
        return Err("一次只查一个标识，不带参数可列出全部模型".into());
    }
    let selector = choice
        .into_string()
        .map_err(|_| CatalogError::InvalidSelector)?;
    Ok(Some(selector))
}

fn report_ambiguity(catalog: &Catalog, ids: &[ModelId]) -> Result<(), Box<dyn Error>> {
    let mut err = io::stderr().lock();
    writeln!(err, "存在多个端点，请从下列完整标识中选择一个重试")?;
    for id in ids {
        show(&mut err, catalog.get(id)?)?;
    }
    Err("未选择模型".into())
}

fn run() -> Result<(), Box<dyn Error>> {
    let choice = parse_args()?;
    let catalog = Catalog::builtin()?;
    let mut out = io::stdout().lock();
    let Some(selector) = choice else {
        for model in catalog.models() {
            show(&mut out, model)?;
        }
        return Ok(());
    };
    match catalog.resolve(&selector) {
        Ok(model) => show(&mut out, model).map_err(Into::into),
        Err(CatalogError::Ambiguous(ids)) => report_ambiguity(&catalog, &ids),
        Err(error) => Err(error.into()),
    }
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
