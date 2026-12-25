use loushang::harness::plugins::*;
fn main() -> Result<(), Error> {
    let mut catalog = Registry::new(&["read"])?;
    let rev = catalog
        .install_file(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/inspect.json"))?;
    println!(
        "{} {}，依赖 {:?}",
        rev.id,
        rev.digest,
        catalog.dependencies(&rev)?
    );
    for c in catalog.inspect(&rev)? {
        println!("{} 需要 {}", c.name, c.operation);
    }
    catalog.enable(&rev, &["read"])?;
    let handle = catalog.bind("inspect_source")?;
    // The trusted host still applies the read policy for every invocation.
    println!("路由到 {}", catalog.resolve(&handle)?);
    catalog.disable(&rev)?;
    assert_eq!(catalog.resolve(&handle), Err(Error::Stale));
    catalog.remove(&rev)?;
    Ok(())
}
