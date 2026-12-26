use loushang::harness::plugins::{
    Registry,
    manifest::{Candidate, Error},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let public=Candidate::builtin("library",br#"{"version":1,"id":"books","capabilities":[{"name":"lookup","description":"Books","operation":"read"}]}"#)?;
    let personal=Candidate::builtin("personal",br#"{"version":1,"id":"notes","capabilities":[{"name":"lookup","description":"Notes","operation":"read"}]}"#)?;
    let selected = [public, personal];
    let registry = Registry::new(&["read"])?;
    match registry.preview(&selected) {
        Err(Error::NameConflict((a, i), (b, _))) => {
            println!(
                "{} 和 {} 都提供 {}，请重新选择",
                selected[a].revision().id,
                selected[b].revision().id,
                selected[a].contributions()[i].name
            );
        }
        Err(other) => return Err(other.into()),
        Ok(_) => return Err("预期发现冲突".into()),
    }
    // 用户明确只保留书目包。
    for item in registry.preview(&selected[..1])? {
        println!("候选 {}，尚未授权", item.revision().id);
    }
    Ok(())
}
