//! 已获准的两个 Skill 专用根和一份内置包，单写者、固定策略、离线读取。
use loushang::harness::plugins::{
    assembly::Reject,
    instances::Error,
    resources::{
        Action, Kind, Package,
        skills::{Error as Discovery, Library, Policy, Rank, Request, Root, State},
    },
};
const PACKAGE: &[u8] = include_bytes!("../data/resources/base.json");
const RAW: &[u8] = include_bytes!("../data/skills/SKILL.md");
const APPROVED: &str = "32724d3696b14d3a5d8676a63cc3d7404cfbdb710322e9324516d831ce8a3b68";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let project = temp.path().join(".agents/skills");
    let user = temp.path().join("user/skills");
    for root in [&project, &user] {
        std::fs::create_dir_all(root.join("citation"))?;
        std::fs::write(root.join("citation/SKILL.md"), RAW)?;
    }
    let roots = [
        Root {
            path: &user,
            rank: Rank::User,
            required: false,
        },
        Root {
            path: &project,
            rank: Rank::Project(0),
            required: false,
        },
    ];
    let mut library = Library::new()?;
    // 模拟项目第一次误用包提示的名字。确认冲突后由维护者恢复已核准原件，再重新发现。
    let file = project.join("citation/SKILL.md");
    std::fs::write(
        &file,
        std::str::from_utf8(RAW)?.replace("cite-source", "outline"),
    )?;
    let conflict = library.discover(
        &roots,
        vec![Package::builtin("library", PACKAGE)?],
        Policy::default(),
        || Ok(()),
    );
    assert_eq!(conflict.err(), Some(Discovery::Conflict));
    assert!(library.report().is_none());
    std::fs::write(&file, RAW)?;
    let stock = Package::builtin("library", PACKAGE)?;
    let plan = library.discover(
        &roots,
        vec![Package::builtin("library", PACKAGE)?],
        Policy::default(),
        || Ok(()),
    )?;
    // 宿主确认当前根映射、相对文件名及独立认可的原件摘要。
    let native = plan
        .report()
        .sources
        .iter()
        .find(|s| {
            s.admit
                && s.root == Some(1)
                && s.relative.as_deref() == Some("citation/SKILL.md")
                && s.revision.digest == APPROVED
        })
        .ok_or("项目引文规则未获核准")?;
    let grants = vec![
        plan.grant(
            &stock.info().source,
            &stock.info().revision,
            &[Kind::Prompt, Kind::Skill],
        )?,
        plan.grant(&native.source, &native.revision, &[Kind::Skill])?,
    ];
    // 固定策略示例。真实服务还要重查写权、撤销、期限和新旧并存预算。
    let approved_report = plan.report().fingerprint.clone();
    library.replace(plan, grants, |_, report| {
        if report.complete && report.sources.len() == 3 && report.fingerprint == approved_report {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    })?;
    // 两根的原件相同。按真实来源判定项目根胜出，只从可选行保存原票。
    let report = library.report().ok_or("目录尚未发布")?;
    let mut copies = report
        .entries
        .iter()
        .filter(|item| item.kind == Kind::Skill && item.name == "cite-source");
    let selected = copies
        .find(|item| item.state == State::Selected)
        .ok_or("引文规则不可用")?;
    assert_eq!(report.sources[selected.owner].root, Some(1));
    assert!(report.entries.iter().any(|item| {
        item.name == selected.name
            && item.kind == selected.kind
            && item.state == State::Shadowed
            && report.sources[item.owner].root == Some(0)
    }));
    let generation = library.generation().to_owned();
    let cite = library.bind(selected.kind, &selected.name)?;
    let outline = library.bind(Kind::Prompt, "outline")?;
    let approve_preview = |r: Request<'_>| {
        if r.generation == generation
            && r.fingerprint == approved_report
            && r.entry.name == "cite-source"
            && r.entry.kind == Kind::Skill
            && r.entry.state == State::Selected
            && r.origin.root == Some(1)
            && r.origin.relative.as_deref() == Some("citation/SKILL.md")
            && r.origin.revision.digest == APPROVED
            && r.action == Action::Preview
            && r.entry.manual_only
        {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    };
    let preview = library.load(&cite, Action::Preview, approve_preview)?;
    assert!(preview.text().starts_with("核对书名"));
    let receipt = preview.request();
    assert_eq!(receipt.origin.revision.digest, APPROVED);
    assert_eq!(receipt.entry.state, State::Selected);
    assert_eq!(receipt.entry.name, "cite-source");
    assert_eq!(receipt.action, Action::Preview);
    // 同一份正文，允许预览的许可不能沿用到准备输入。
    assert_eq!(
        library
            .load(&cite, Action::PrepareInput, |r| {
                assert_eq!(r.generation, generation);
                assert_eq!(r.entry.name, "cite-source");
                assert_eq!(r.entry.kind, Kind::Skill);
                assert_eq!(r.fingerprint, approved_report);
                assert_eq!(r.action, Action::PrepareInput);
                Err(Reject::Product)
            })
            .err(),
        Some(Error::Rejected(Reject::Product))
    );
    let prompt = library.load(&outline, Action::PrepareInput, |r| {
        if r.generation == generation
            && r.fingerprint == approved_report
            && r.entry.kind == Kind::Prompt
            && r.origin.revision == stock.info().revision
            && r.origin.source == stock.info().source
            && r.entry.name == "outline"
            && r.action == Action::PrepareInput
        {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    })?;
    assert_eq!(prompt.text(), "按章节整理证据。");
    // 目录已改变。这次刷新将因预算不足失败。
    std::fs::write(&file, b"changed on disk")?;
    let failed = library.discover(
        &roots,
        vec![stock],
        Policy {
            entries: 1,
            ..Policy::default()
        },
        || Ok(()),
    );
    assert!(matches!(failed, Err(Discovery::Incomplete { .. })));
    assert_eq!(library.generation(), generation);
    // 沿用原票，重新核准用途，只能读取上次成功装配时的冻结正文。
    let retained = library.load(&cite, Action::Preview, approve_preview)?;
    assert_eq!(retained.request().generation, generation);
    assert_eq!(retained.text(), "核对书名和页码。\n缺失的页码单独标记。\n");
    library.revoke();
    assert_eq!(
        library.load(&cite, Action::Preview, |_| panic!()).err(),
        Some(Error::Stale)
    );
    println!("修正重名后按项目优先级读取原文，仅准预览，预算不足保留旧代，撤销后旧选择失效");
    Ok(())
}
