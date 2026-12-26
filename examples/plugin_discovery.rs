use loushang::harness::plugins::{
    Registry,
    manifest::{Candidate, Directory},
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let sandbox = tempfile::tempdir()?;
    std::fs::write(
        sandbox.path().join("notes.json"),
        r#"{"version":1,"id":"notes","dependencies":["base"],"capabilities":[{"name":"lookup","description":"查阅资料","operation":"read"}]}"#,
    )?;
    let dir = Directory::open(sandbox.path())?;
    println!("可选文件 {:?}", dir.names());
    let chosen = dir.inspect("notes.json")?;
    let builtin=Candidate::builtin("library",br#"{"version":1,"id":"base","capabilities":[{"name":"catalog","description":"List books","operation":"read"}]}"#)?;
    let selected = [chosen, builtin];
    let registry = Registry::new(&["read"])?;
    for item in registry.preview(&selected)? {
        let revision = item.revision();
        println!(
            "{} 格式 v{} 来自 {:?}，内容 {}，依赖 {:?}",
            revision.id,
            item.format_version(),
            item.source(),
            revision.digest,
            item.dependencies()
        );
        for c in item.contributions() {
            println!("{} 请求 {}", c.name, c.operation);
        }
    }
    println!("预检结束，活动工具数 {}", registry.active().count());
    Ok(())
}
