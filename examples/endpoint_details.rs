//! Compare the actual choices without sending a request or selecting a default.
use loushang::ai::{Catalog, CatalogError};

fn main() -> Result<(), CatalogError> {
    let catalog = Catalog::builtin()?;
    let candidates = match catalog.resolve("kimi-code/kimi-for-coding") {
        Ok(model) => vec![model.id().clone()],
        Err(CatalogError::Ambiguous(ids)) => ids,
        Err(error) => return Err(error),
    };
    for id in candidates {
        let model = catalog.get(&id)?;
        println!(
            "{}  {:?}  {}  声明区域 {}  声明通道 {}",
            id,
            model.source(),
            model.base_url(),
            model.region().unwrap_or("未声明"),
            model.lane().unwrap_or("未声明")
        );
    }
    Ok(())
}
