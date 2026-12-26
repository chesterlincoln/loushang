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
    // Neither invalid candidate can replace the last working choice.
    let mut draft: serde_json::Value = serde_json::from_str(include_str!("../data/lab.json"))?;
    draft["bindings"][0]["id"] = "lab:west:reviewer".into();
    for (field, value) in [
        ("input", serde_json::json!(["text", "text"])),
        ("unknown", serde_json::json!(true)),
    ] {
        let mut candidate = draft.clone();
        candidate["bindings"][0]["capabilities"][field] = value;
        match extended.with_json(&serde_json::to_string_pretty(&candidate)?) {
            Ok(_) => return Err("无效的模型配置未被拒绝".into()),
            Err(error) => println!(
                "新目录校验失败，继续使用 {}。{error}",
                extended.get(choice.id())?.id()
            ),
        }
    }
    Ok(())
}
