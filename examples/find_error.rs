//! 合成目录已准许扫描、反复查询和结果披露。第二轮只收窄可调用工具，历史仍授权。
#[path = "find_error/local.rs"]
mod local;
use local::{Host, ModelStub};
use loushang::{
    agent::Exit,
    ai::{CallOptions, Catalog, Model},
    harness::{
        Binding, Session,
        governance::{Product, Start, Turn},
        managed::{Error as ManagedError, Managed},
        tools::{Change, Registration, View},
    },
    hosting::{Cancellation, WorkspaceRoots},
    production::coding::project::{Project, Search},
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::Path,
};

type Error = Box<dyn std::error::Error>;
const TOOLS: [&str; 3] = ["ls", "find", "grep"];

fn turn(model: &Model, stop: &Cancellation, full: bool) -> Turn {
    let mut turn = Turn::new(model.clone());
    turn.options = CallOptions::with_adapter(ModelStub(full));
    turn.options.cancellation = stop.clone();
    turn.limits.tools = 4;
    turn
}
async fn ask(
    session: &mut Managed<'_>,
    prompt: &str,
    model: &Model,
    stop: &Cancellation,
) -> Result<(), Error> {
    let rows = TOOLS.map(|name| Registration {
        name: name.into(),
        source: "coding".into(),
        allowed: true,
    });
    let before = session.status()?.selection;
    let view = session
        .publish(&before, &rows)
        .map_err(|_| "未发布，请核对披露许可")?;
    let result = session
        .start(&view, "locate", prompt, turn(model, stop, true), None)
        .await?;
    if !matches!(result,Start::Finished(r) if r.exit==Exit::Complete && r.tools==3) {
        return Err("未完成检索".into());
    }
    narrow(session, model, stop, view, rows).await
}
async fn narrow(
    session: &mut Managed<'_>,
    model: &Model,
    stop: &Cancellation,
    view: View,
    mut rows: [Registration; 3],
) -> Result<(), Error> {
    rows[2].allowed = false;
    let narrow = session.publish(&view, &rows)?;
    let fresh = session.edit(&narrow, Change::ResetAll)?;
    let stale = session
        .start(&view, "old", "继续", turn(model, stop, true), None)
        .await;
    if fresh.active() != TOOLS[..2] || !matches!(stale, Err(ManagedError::Choice(_))) {
        return Err("工具范围不符".into());
    }
    let result = session
        .start(
            &fresh,
            "check",
            "还能查内容吗？",
            turn(model, stop, false),
            None,
        )
        .await?;
    if !matches!(result,Start::Finished(r) if r.exit==Exit::Complete && r.tools==0) {
        return Err("未完成权限核对".into());
    }
    Ok(())
}

fn local_model() -> Result<Model, Error> {
    Ok(Catalog::builtin()?
        .resolve("deepseek:deepseek-v4-pro")?
        .clone())
}

async fn analyze(home: &Path, roots: &WorkspaceRoots) -> Result<String, Error> {
    let project = Project::open(roots, "定位 E_ZERO")?;
    let stop = Cancellation::new();
    let search = project.search(".", &["rs"], &stop)?;
    run(home, roots, search, project.request(), stop).await
}
async fn run(
    home: &Path,
    roots: &WorkspaceRoots,
    mut search: Search<'_>,
    prompt: &str,
    stop: Cancellation,
) -> Result<String, Error> {
    let model = local_model()?;
    let binding = Binding {
        session: "demo".into(),
        workspace: search.revision(),
        product: "coding.search.v1".into(),
        model: model.id().to_string(),
    };
    let writer = Session::open(home.join("state"), binding.clone())?;
    let mut host = Host {
        roots,
        binding,
        answer: String::new(),
        report: None,
        allow: std::env::args_os().len() == 1,
    };
    let (mut session, mut recovery) =
        Managed::bind(writer, &mut search, &mut host, model.clone(), &TOOLS)?;
    let result = ask(&mut session, prompt, &model, &stop).await;
    drop(session);
    if recovery.take()?.is_some() {
        return Err("出现未决操作".into());
    }
    result?;
    confirm(&mut search, &host, &stop)
}

// 宿主另外批准这两个合成文件的本地行读。取报告使用已提交的观察，不信任模型复述。
fn confirm(search: &mut Search<'_>, host: &Host<'_>, stop: &Cancellation) -> Result<String, Error> {
    let id = host.report.as_deref().ok_or("缺少已提交报告")?;
    let report = search.take_report(id)?;
    let files = report.files();
    if report.has_omissions() || files.len() != 2 {
        return Err("报告不完整".into());
    }
    for (file, path) in files.iter().zip(["src/bill.rs", "src/unit.rs"]) {
        if file.path() != path {
            return Err("请重新核准文件".into());
        }
        check_line(search, file, stop)?;
    }
    host.roots.verify()?;
    render(&host.answer, id)
}

fn render(response: &str, id: &str) -> Result<String, Error> {
    let (reference, answer) = response.split_once('\n').ok_or("缺少报告引用")?;
    if reference != id {
        return Err("模型引用与报告不符".into());
    }
    Ok(format!("{answer}\n已核对原报告。"))
}

fn check_line(
    search: &Search<'_>,
    file: &loushang::hosting::discovery::Found,
    stop: &Cancellation,
) -> Result<(), Error> {
    let n = file.locations().first().ok_or("缺少位置")?.line;
    let part = search.discovery().read_lines(file, n..=n, stop)?;
    if !part.text().contains("E_ZERO") {
        return Err("请重新定位".into());
    }

    Ok(())
}

fn sample() -> Result<(tempfile::TempDir, WorkspaceRoots), Error> {
    let dir = tempfile::tempdir()?;
    let repo = dir.path().join("repo");
    let state = dir.path().join("state");
    fs::create_dir_all(repo.join("src"))?;
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    fs::write(repo.join("src/bill.rs"), "private\nE_ZERO")?;
    fs::write(repo.join("src/unit.rs"), "E_ZERO private")?;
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
