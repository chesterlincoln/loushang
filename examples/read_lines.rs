//! 已确认本地读取整个临时目录，仅允许模型看两个指定范围。
#[path = "read_lines/local.rs"]
mod local;
use local::{Host, ModelStub};
use loushang::{
    agent::Exit,
    ai::{CallOptions, Catalog},
    harness::{
        Binding, Session,
        governance::{Product, Start, Turn},
        managed::Managed,
        plugins::Registry,
        tools::Registration,
    },
    hosting::{
        Cancellation, Grant, WorkspaceRoots,
        discovery::{Discovery, Query, Report},
    },
    production::coding::{
        project::{Profile, Project},
        study::{Scope, Study, Window},
    },
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::Path,
};

type Error = Box<dyn std::error::Error>;
const TOOLS: [&str; 2] = ["read_lines", "read"];

fn authorize<'a>(
    search: &Discovery,
    report: &'a Report,
    stop: &Cancellation,
) -> Result<(usize, Window<'a>), Error> {
    let [file] = report.files() else {
        return Err("请核对检索范围".into());
    };
    if report.has_omissions() || file.path() != "bill.rs" {
        return Err("检索不完整或路径不符".into());
    }
    let n = file.locations().first().ok_or("缺少命中行")?.line;
    let lines = n.saturating_sub(1)..=n;
    let part = search.read_lines(file, lines.clone(), stop)?;
    if part.text() != "let unit = base();\namount(unit)\n" {
        return Err("请重新核准片段".into());
    }
    Ok((
        n,
        Window {
            file,
            lines,
            digest: part.digest(),
        },
    ))
}

async fn analyze(home: &Path, roots: &WorkspaceRoots) -> Result<String, Error> {
    let task = Project::open(roots, "为什么金额一直为零？")?;
    let stop = Cancellation::new();
    let scope = Scope::open(&task, ".", &["rs"])?;
    let search = scope.discovery();
    let report = search.inspect(Query::Literal("amount("), &stop)?;
    let (n, window) = authorize(search, &report, &stop)?;
    let full = [Grant {
        path: "unit.rs".into(),
        writable: false,
    }];
    let mut study = scope.select(&[window], &stop)?.with_files(
        Profile::ReadOnly,
        &full,
        full.to_vec(),
        Registry::new(&[])?,
    )?;
    let prompt = format!("{} 核对 bill.rs 第 {n} 行。", task.request());
    run(home, roots, &mut study, &prompt, stop).await
}

async fn run(
    home: &Path,
    roots: &WorkspaceRoots,
    study: &mut Study<'_>,
    prompt: &str,
    stop: Cancellation,
) -> Result<String, Error> {
    let model = Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone();
    let binding = Binding {
        session: "demo".into(),
        workspace: study.revision(),
        product: "coding.study.v1".into(),
        model: model.id().to_string(),
    };
    let writer = Session::open(home.join("state"), binding.clone())?;
    let mut host = Host {
        roots,
        binding,
        answer: String::new(),
        allow: std::env::args_os().len() == 1,
    };
    let mut turn = Turn::new(model.clone());
    turn.options = CallOptions::with_adapter(ModelStub);
    turn.options.cancellation = stop;
    turn.limits.tools = 4;
    let (mut session, mut recovery) = Managed::bind(writer, study, &mut host, model, &TOOLS)?;
    let result = ask(&mut session, prompt, turn).await;
    drop(session);
    if recovery.take()?.is_some() {
        return Err("出现未决操作".into());
    }
    result?;
    roots.verify()?;
    Ok(host.answer)
}

async fn ask(session: &mut Managed<'_>, prompt: &str, turn: Turn) -> Result<(), Error> {
    let rows = TOOLS.map(|name| Registration {
        name: name.into(),
        source: "coding".into(),
        allowed: true,
    });
    let before = session.status()?.selection;
    let view = session
        .publish(&before, &rows)
        .map_err(|_| "未发布，请核对披露许可")?;
    let result = session.start(&view, "explain", prompt, turn, None).await?;
    if !matches!(result,Start::Finished(r) if r.exit==Exit::Complete && r.tools==4) {
        return Err("未完成分析".into());
    }
    Ok(())
}

fn sample() -> Result<(tempfile::TempDir, WorkspaceRoots), Error> {
    let dir = tempfile::tempdir()?;
    let repo = dir.path().join("repo");
    let state = dir.path().join("state");
    fs::create_dir(&repo)?;
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    let file = format!(
        "// private{}\nlet unit = base();\namount(unit)\nprivate",
        "x".repeat(240 * 1024)
    );
    fs::write(repo.join("bill.rs"), file)?;
    fs::write(repo.join("unit.rs"), "fn base() -> u32 { 0 }\n")?;
    let roots = WorkspaceRoots::open(repo, state, &[])?;
    Ok((dir, roots))
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let (dir, roots) = sample()?;
    let answer = analyze(dir.path(), &roots).await;
    roots.try_release().map_err(|(err, _)| err)?;
    dir.close()?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", answer?)?;
    Ok(out.flush()?)
}
