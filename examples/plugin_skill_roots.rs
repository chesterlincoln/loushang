//! 模拟用户独立批准两层项目根和两处用户根，项目规则可预览，用户层扫描超额。
use loushang::harness::plugins::{
    assembly::Reject,
    resources::{
        Action, Kind, Package,
        skills::{
            Error as Discovery, Library, Policy, Rank, State, Stop,
            roots::{
                Check, Error as RootError, Input, Kind as SiteKind, Layout, MIGRATION, Marker,
            },
        },
    },
};
use std::fs;
const SKILL: &[u8] = include_bytes!("../data/skills/SKILL.md");
const APPROVED: &str = "32724d3696b14d3a5d8676a63cc3d7404cfbdb710322e9324516d831ce8a3b68";
const BASE: &[u8] = include_bytes!("../data/resources/base.json");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let temp = tempfile::tempdir()?;
    let repo = temp.path().join("reading");
    let cwd = repo.join("edition");
    let home = temp.path().join("home");
    fs::create_dir_all(repo.join(".git"))?;
    fs::create_dir_all(cwd.join("skills"))?;
    for path in [repo.join(".agents/skills"), home.join(".agents/skills")] {
        fs::create_dir_all(&path)?;
        fs::write(path.join("SKILL.md"), SKILL)?;
    }
    let input = Input {
        cwd: &cwd,
        boundary: Some(temp.path()),
        user_home: &home,
        platform_home: None,
        temporary: &[],
        resources: &[],
    };
    // 从审批开始到调用返回，宿主须保持目录映射与会话策略稳定，变动时重新解析。
    // 本地夹具的宿主知道真实边界。正式服务还须核对会话、写者、期限和撤销状态。
    let metadata = |q: Check<'_>| match q {
        Check::Inspect { dir, .. } | Check::Legacy { dir, .. } if dir == cwd || dir == repo => {
            Ok(())
        }
        Check::Trust {
            dir,
            marker: Marker::Directory,
        } if dir == repo => Ok(()),
        Check::Continue => Ok(()),
        _ => Err(Stop::Denied),
    };
    let layout = Layout::resolve(input, metadata)?;
    for distance in layout.migrations() {
        println!("项目上行 {distance} 层，{MIGRATION}");
    }
    for (index, site) in layout.sites().iter().enumerate() {
        println!("待核准根 {index} {:?} {:?}", site.kind, site.rank);
    }
    // 用户事先核准的准确路径和范围，不能由发现结果生成。
    let permitted = [
        (
            cwd.join(".agents/skills"),
            Rank::Project(0),
            SiteKind::ProjectShared,
        ),
        (
            cwd.join(".loushang/skills"),
            Rank::Project(0),
            SiteKind::ProjectPrivate,
        ),
        (
            repo.join(".agents/skills"),
            Rank::Project(1),
            SiteKind::ProjectShared,
        ),
        (
            repo.join(".loushang/skills"),
            Rank::Project(1),
            SiteKind::ProjectPrivate,
        ),
        (
            home.join(".agents/skills"),
            Rank::User,
            SiteKind::UserShared,
        ),
        (
            home.join(".loushang/skills"),
            Rank::User,
            SiteKind::Platform,
        ),
    ];
    let mut lib = Library::new()?;
    let stock = Package::builtin("reading", BASE)?;
    let approve = |q: Check<'_>| match q {
        Check::Read { index, site } => {
            if permitted.get(index).is_some_and(|(path, rank, kind)| {
                *path == site.path && *rank == site.rank && *kind == site.kind && !site.required
            }) {
                Ok(())
            } else {
                Err(Stop::Denied)
            }
        }
        other => metadata(other),
    };
    let refused = layout.discover(&lib, vec![], Policy::default(), |q| match q {
        Check::Read { index: 5, .. } => Err(Stop::Denied),
        other => approve(other),
    });
    assert_eq!(refused.err(), Some(RootError::Stopped(Stop::Denied)));
    assert!(lib.report().is_none());
    println!("根 5 被拒绝，本次未开始扫描。核准全部根后重试。");
    let plan = layout.discover(
        &lib,
        vec![Package::builtin("reading", BASE)?],
        Policy {
            entries: 1,
            ..Policy::default()
        },
        approve,
    )?;
    let report = plan.report();
    if !report.complete {
        println!(
            "发现不完整，受影响的等级从 {:?} 开始。检查扫描额度后重新发现。",
            report.barrier
        );
        for (index, root) in report.roots.iter().enumerate() {
            println!("根 {index} {:?}", root.coverage);
        }
        for entry in &report.entries {
            let location = report.sources[entry.owner]
                .root
                .map_or_else(|| "显式包".into(), |i| format!("根 {i}"));
            println!(
                "{:?} 来源 {}（{location}）状态 {:?}",
                entry.kind, entry.owner, entry.state
            );
        }
    }
    let chosen = report
        .entries
        .iter()
        .find(|e| e.name == "cite-source" && e.kind == Kind::Skill && e.state == State::Selected)
        .ok_or("未选中项目规则")?;
    let source = &report.sources[chosen.owner];
    if source.root != Some(2)
        || source.relative.as_deref() != Some("SKILL.md")
        || source.revision.digest != APPROVED
    {
        return Err("未经批准的来源".into());
    }
    let grants = vec![
        plan.grant(&source.source, &source.revision, &[Kind::Skill])?,
        plan.grant(
            &stock.info().source,
            &stock.info().revision,
            &[Kind::Prompt, Kind::Skill],
        )?,
    ];
    let fingerprint = report.fingerprint.clone();
    lib.replace(plan, grants, |_, r| {
        if r.fingerprint == fingerprint && r.barrier == Some(Rank::User) && r.sources.len() == 2 {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    })?;
    let generation = lib.generation().to_owned();
    let ticket = lib.bind(Kind::Skill, "cite-source")?;
    let refresh = layout.discover(&lib, vec![], Policy::default(), |q| match q {
        Check::Continue => Err(Stop::Cancelled),
        other => approve(other),
    });
    assert!(matches!(
        refresh,
        Err(RootError::Discovery(Discovery::Stopped(Stop::Cancelled)))
    ));
    assert_eq!(generation, lib.generation());
    println!("用户取消刷新，仍需核准旧代预览。");
    let body = lib.load(&ticket, Action::Preview, |r| {
        if r.generation == generation
            && r.fingerprint == fingerprint
            && r.origin.root == Some(2)
            && r.origin.revision.digest == APPROVED
            && r.entry.kind == Kind::Skill
            && r.entry.name == "cite-source"
            && r.action == Action::Preview
        {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    })?;
    assert!(body.text().starts_with("核对书名"));
    println!("已核实来源，项目规则可以预览。");
    lib.revoke();
    Ok(())
}
