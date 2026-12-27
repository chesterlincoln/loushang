#[path = "../site.rs"]
mod site;
use loushang::harness::{Action, ForkPoint};
use site::{Result, Site};
use std::io::{self, Write};

fn main() -> Result<()> {
    let site = Site::new()?;
    record(&site)?;
    branch(&site)?;
    show(&site)
}

fn record(site: &Site) -> Result<()> {
    let mut writer = site.start()?;
    writer.apply(
        "question",
        Action::Begin {
            prompt: "核实改动".into(),
        },
    )?;
    writer.apply(
        "answer",
        Action::Assistant {
            text: "下一步运行检查".into(),
            calls: vec![],
        },
    )?;
    Ok(())
}

fn branch(site: &Site) -> Result<()> {
    let listing = site.list()?;
    let row = listing
        .rows()
        .iter()
        .find(|r| r.id() == "draft")
        .ok_or("找不到草稿")?;
    // 用户只同意复制这个合成草稿中的第一条。不会自动启动子会话。
    row.fork(
        site.path(),
        site,
        ForkPoint::Before(2),
        "alternative",
        |view, point, id| {
            id == "alternative"
                && view.binding().session == "draft"
                && view.revision() == 2
                && point == ForkPoint::Before(2)
                && view.ancestry().is_empty()
        },
    )?;
    Ok(())
}

fn show(site: &Site) -> Result<()> {
    let reopened = site.list()?;
    let links = reopened.branches(site, |_, _, e| {
        e.parent == "draft" && e.child == "alternative"
    })?;
    let [edge] = links.as_slice() else {
        return Err("来源未核实".into());
    };
    writeln!(
        io::stdout().lock(),
        "{} → {}，从原来的 {} 条中复制 {} 条，尚未接管",
        edge.parent,
        edge.child,
        edge.revision,
        edge.copied
    )?;
    Ok(())
}
