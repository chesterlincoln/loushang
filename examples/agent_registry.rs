//! Local assignments only. The host owns dispatch, access checks and shutdown.
use loushang::harness::registry::{Error, Registry};

fn main() -> Result<(), Error> {
    let tree = Registry::new(3, 2)?;
    let root = tree.root();
    let mut analysis = tree.reserve(&root, "analysis")?.commit();
    let mut review = tree.reserve(&analysis.agent(), "review")?.commit();
    let target = tree.resolve(&root, "review")?;
    println!("核验任务交给 {}", target.path());
    match tree.reserve(&root, "summary") {
        Err(Error::Capacity) => println!("名额已满，等待核验任务关闭"),
        Err(error) => return Err(error),
        Ok(_) => panic!("root, analysis and review already fill all three slots"),
    }
    // In this example all work is synchronous and already done.
    review.confirm_closed()?;
    let mut summary = tree.reserve(&root, "summary")?.commit();
    println!("汇总任务交给 {}", summary.agent().path());
    summary.confirm_closed()?;
    analysis.confirm_closed()?;
    assert!(tree.descendants(&root)?.is_empty());
    Ok(())
}
