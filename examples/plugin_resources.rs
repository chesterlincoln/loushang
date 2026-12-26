//! 单写者阅读室。只对受信目录中特定版本的两份原件开放提纲准备。
use loushang::harness::plugins::{
    assembly::Reject,
    instances::Error,
    manifest::Directory,
    resources::{Action, Catalog, Kind, Package, Request},
};

const BASE: &[u8] = include_bytes!("../data/resources/base.json");
const DESK: &[u8] = include_bytes!("../data/resources/desk.json");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("desk.json"), DESK)?;
    let dir = Directory::open(root.path())?;
    // 管理者已选定专用目录、文件名、内置标签和两个确切版本。
    let local = Package::local(&dir, "desk.json")?;
    let stock = Package::builtin("library", BASE)?;
    let approved = Package::builtin("expected", DESK)?;
    let mut catalog = Catalog::new()?;
    let plan = catalog.prepare(vec![
        Package::local(&dir, "desk.json")?,
        Package::builtin("library", BASE)?,
    ])?;
    let kinds = [Kind::Prompt, Kind::Skill];
    let grants = vec![
        plan.grant(&local.info().source, &approved.info().revision, &kinds)?,
        plan.grant(&stock.info().source, &stock.info().revision, &kinds)?,
    ];
    catalog.replace(plan, grants, |_, selection| {
        if selection.len() == 2
            && selection[0].revision == approved.info().revision
            && selection[1].revision == stock.info().revision
        {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    })?;
    // 选择时捕获句柄。对这次读取，允许本地引用格式进入提纲，Skill 只供预览。
    let generation = catalog.generation().to_owned();
    let selected = catalog
        .list()
        .iter()
        .find(|p| p.source == local.info().source && p.revision == approved.info().revision)
        .ok_or("未找到获准的阅读室包")?;
    let capture = |kind, name: &str| {
        let item = selected
            .items
            .iter()
            .find(|i| i.kind == kind && i.name == name)
            .ok_or(loushang::harness::plugins::Error::Inactive)?;
        catalog.bind(item.kind, &item.name)
    };
    let format = capture(Kind::Prompt, "format")?;
    let cite = capture(Kind::Skill, "cite")?;
    let permit = |r: Request<'_>| {
        if r.generation == generation
            && r.package.source == local.info().source
            && r.package.revision == approved.info().revision
            && matches!(
                (r.item.kind, r.item.name.as_str(), r.action),
                (Kind::Prompt, "format", Action::PrepareInput)
                    | (Kind::Skill, "cite", Action::Preview)
            )
        {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    };
    let preview = catalog.load(&cite, Action::Preview, permit)?;
    assert_eq!(preview.request().item.bytes, preview.text().len());
    assert_eq!(
        catalog.load(&cite, Action::PrepareInput, permit).err(),
        Some(Error::Rejected(Reject::Product))
    );
    let prompt = catalog.load(&format, Action::PrepareInput, permit)?;
    let outline = format!("资料阅读\n{}", prompt.text());
    assert_eq!(outline, "资料阅读\n按书名、版本、页码列出引文。");
    catalog.revoke();
    assert_eq!(
        catalog.load(&format, Action::PrepareInput, permit).err(),
        Some(Error::Stale)
    );
    println!("已准备阅读提纲，Skill 仅限预览，撤销后旧选择失效");
    Ok(())
}
