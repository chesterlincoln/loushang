//! Add an explicitly supplied route without changing any existing snapshots.
use loushang::ai::Catalog;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let original = Catalog::builtin()?;
    let extended = original.with_json(include_str!("../data/lab.json"))?;
    let choice = extended.resolve("lab/writer")?;
    println!(
        "{} → {} ({})",
        choice.id(),
        choice.base_url(),
        choice.protocol()
    );
    println!(
        "目录中有 {} 项，原快照仍为 {} 项",
        extended.models().len(),
        original.models().len()
    );
    Ok(())
}
