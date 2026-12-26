//! 在受信宿主的两个内置版本之间切换，演示预算拒绝、换代与卸载。
use loushang::harness::plugins::{
    Error, Registry,
    assembly::{self, Grant, Plan, Reject},
    manifest::{Candidate, Source},
};
const FIRST: &str = r#"{"version":1,"id":"index","capabilities":[{"name":"find","operation":"read","description":"按标题"}]}"#;
const SECOND: &str = r#"{"version":1,"id":"index","capabilities":[{"name":"find","operation":"read","description":"按标题"},{"name":"author","operation":"read","description":"按作者"}]}"#;

fn approve(
    registry: &Registry,
    trusted: &'static str,
) -> Result<(Plan, Vec<Grant>), Box<dyn std::error::Error>> {
    let item = Candidate::builtin("library", trusted.as_bytes())?;
    let revision = item.revision().clone();
    let plan = registry.prepare(vec![item])?;
    if let Some([current]) = registry.composition() {
        // 仅向当前管理者展示版本和工具名。
        for (label, item) in [("原版", current), ("新版", &plan.selected()[0])] {
            let names = item
                .contributions()
                .iter()
                .map(|c| c.name.as_str())
                .collect::<Vec<_>>();
            println!(
                "{label} {} 提供 {}",
                item.revision().digest,
                names.join("、")
            );
        }
    }
    let grant = plan.grant(&Source::Builtin("library".into()), &revision, &["read"])?;
    Ok((plan, vec![grant]))
}

fn budget(max: usize) -> impl FnOnce(&[&Candidate]) -> Result<(), Reject> {
    move |order| {
        if order.iter().map(|p| p.contributions().len()).sum::<usize>() > max {
            return Err(Reject::Budget);
        }
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut registry = Registry::new(&["read"])?;
    let (initial, grants) = approve(&registry, FIRST)?;
    registry.publish(initial, grants, budget(1))?;
    let old = registry.bind("find")?;
    let (update, grants) = approve(&registry, SECOND)?;
    match registry.publish(update, grants, budget(1)) {
        Err(assembly::Error::Rejected(Reject::Budget)) => {
            println!("额度不足，原有查询仍映射到 {}", registry.resolve(&old)?)
        }
        Err(err) => return Err(err.into()),
        Ok(()) => return Err("超出预算的发布应被拒绝".into()),
    }
    let (retry, grants) = approve(&registry, SECOND)?;
    registry.publish(retry, grants, budget(2))?;
    assert_eq!(registry.resolve(&old), Err(Error::Stale));
    let author = registry.bind("author")?;
    println!("新查询映射到 {}", registry.resolve(&author)?);
    let clear = registry.prepare(vec![])?;
    println!("确认卸载 {} 个包", clear.replaced().len());
    registry.publish(clear, vec![], |_| Ok(()))?;
    assert_eq!(registry.resolve(&author), Err(Error::Stale));
    println!("剩余活动工具 {}", registry.active().count());
    Ok(())
}
