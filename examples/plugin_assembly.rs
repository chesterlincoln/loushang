//! 阅读室宿主只接受这两个已核对的包。执行时另查可读资料范围。
use loushang::harness::plugins::{
    Error, Handle, Registry, Revision,
    assembly::Reject,
    manifest::{Candidate, Directory, Source},
};

const BASE: &str = r#"{"version":1,"id":"base","capabilities":[{"name":"catalog","operation":"read","description":"书目"}]}"#;
const NOTES: &str = r#"{"version":1,"id":"notes","dependencies":["base"],"capabilities":[{"name":"find","operation":"read","description":"阅读笔记"}]}"#;

fn query<'a>(
    registry: &Registry,
    handle: &Handle,
    title: &str,
    shelf: &'a [(&str, &str)],
) -> Result<&'a str, Error> {
    if registry.resolve(handle)? != "read" || title != "公开笔记" {
        return Err(Error::Denied);
    }
    shelf
        .iter()
        .find(|(name, _)| *name == title)
        .map(|(_, text)| *text)
        .ok_or(Error::Inactive)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("notes.json"), NOTES)?;
    // 模拟管理者先在受信目录核准来源，再检查本次选择。只对批准的来源和修订签发许可。
    let approved = Directory::open(root.path())?.inspect("notes.json")?;
    let chosen = Directory::open(root.path())?.inspect("notes.json")?;
    let built_in = Candidate::builtin("library", BASE.as_bytes())?;
    let mut registry = Registry::new(&["read"])?;
    let plan = registry.prepare(vec![chosen, built_in])?;

    // 宿主只批准上面明确选取的本地来源、事先核准的修订及 read 操作。
    let notes = Revision {
        id: "notes".into(),
        digest: "c960d2ee3b21e007e6bd95a8ad5fa73445336e75ea8b0398374179d46eb98f37".into(),
    };
    let base = Revision {
        id: "base".into(),
        digest: "6e6f46fecf4d01de8fc0f5f04224afd1e2fd0674a3b203aceeffd1b352b58807".into(),
    };
    let grants = vec![
        plan.grant(approved.source(), &notes, &["read"])?,
        plan.grant(&Source::Builtin("library".into()), &base, &["read"])?,
    ];
    registry.publish(plan, grants, |ordered| {
        if ordered
            .iter()
            .map(|c| c.contributions().len())
            .sum::<usize>()
            > 2
        {
            return Err(Reject::Budget);
        }
        Ok(())
    })?;
    let handle = registry.bind("find")?;
    let shelf = [("公开笔记", "第三章介绍借阅规则"), ("内部笔记", "会员信息")];
    println!("{}", query(&registry, &handle, "公开笔记", &shelf)?);
    assert_eq!(
        query(&registry, &handle, "内部笔记", &shelf),
        Err(Error::Denied)
    );
    println!("同一工具访问内部笔记被拒绝");
    Ok(())
}
