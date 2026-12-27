use loushang::ai::{Catalog, CatalogError};

fn main() -> Result<(), CatalogError> {
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("kimi-code:kimi-code-anthropic:kimi-for-coding")?;
    println!("{}", model.id());
    Ok(())
}
