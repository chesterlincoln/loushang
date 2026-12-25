//! cargo run --example select_model -- kimi-code:kimi-code-anthropic:kimi-for-coding
use loushang::ai::{Catalog, CatalogError};
use std::process::ExitCode;

fn main() -> ExitCode {
    let catalog = match Catalog::builtin() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("目录不可用 {error}");
            return ExitCode::FAILURE;
        }
    };
    let Some(choice) = std::env::args().nth(1) else {
        for model in catalog
            .models()
            .filter(|m| m.capabilities().tool_use && m.capabilities().stream)
        {
            println!(
                "{}  {}  {}  {}",
                model.id(),
                model.display_name(),
                model.protocol(),
                model.capabilities().context_window
            );
        }
        return ExitCode::SUCCESS;
    };
    match catalog.resolve(&choice) {
        Ok(model) => {
            println!("保存下次使用的完整标识 {}", model.id());
            ExitCode::SUCCESS
        }
        Err(CatalogError::Ambiguous(options)) => {
            eprintln!("请使用完整标识重试");
            for id in options {
                eprintln!("  {id}");
            }
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("无法选择模型 {error}");
            ExitCode::FAILURE
        }
    }
}
