//! 两次分别核准的静态装配。测试宿主只处理自己创建的合成文件。
#[path = "explain/local.rs"]
mod local;
use local::{Mode, Run};
use loushang::{
    harness::plugins::Registry,
    hosting::{Cancellation, Grant, WorkspaceRoots, discovery::Report},
    production::coding::{
        project::{Inquiry, Project},
        study::Window,
    },
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::Path,
};

type Error = Box<dyn std::error::Error>;

async fn locate(state: &Path, roots: &WorkspaceRoots, mode: Mode) -> Result<String, Error> {
    let project = Project::open(roots, "定位 E_ZERO")?;
    let stop = Cancellation::new();
    let mut task = project.inquiry("src", &["rs"], &stop, 20 * 1024 * 1024)?;
    let session = Run {
        roots,
        state,
        stop: &stop,
        mode,
    };
    let id = session.start(&mut task.locate()?, false).await?;
    let report = task.accept(&id)?;
    confirm(&mut task, &session, &report).await
}

async fn confirm(
    task: &mut Inquiry<'_>,
    session: &Run<'_>,
    report: &Report,
) -> Result<String, Error> {
    let [file] = report.files() else {
        return Err("需要核对候选".into());
    };
    let [hit] = file.locations() else {
        return Err("请核对命中范围".into());
    };
    if report.has_omissions() || file.path() != "src/bill.rs" {
        return Err("请重新核准范围".into());
    }
    let line = hit.line;
    let permit = task.preview(file, line..=line)?;
    if permit.text() != "E_ZERO\n" {
        return Err("未经核准的内容".into());
    }
    read(
        task,
        session,
        &[Window {
            file,
            lines: line..=line,
            digest: permit.digest(),
        }],
    )
    .await?;
    let current = task.preview(file, line..=line)?;
    if current.digest() != permit.digest() {
        return Err("文件变化，请重新定位".into());
    }
    session.roots.verify()?;
    Ok(format!(
        "{} 第 {} 行，字节 {}\n字节偏移从 0 起算",
        file.path(),
        hit.line,
        hit.byte
    ))
}

async fn read(
    task: &mut Inquiry<'_>,
    session: &Run<'_>,
    windows: &[Window<'_>],
) -> Result<(), Error> {
    let grants = [Grant {
        path: "guide.md".into(),
        writable: false,
    }];
    let mut mixed = task.select(windows, Some((&grants, Registry::new(&[])?)))?;
    session.start(&mut mixed, true).await?;
    Ok(())
}

fn sample() -> Result<(tempfile::TempDir, WorkspaceRoots), Error> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("repo");
    let state = dir.path().join("state");
    fs::create_dir_all(root.join("src"))?;
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    fs::write(root.join("src/bill.rs"), "PRIVATE\nE_ZERO\nPRIVATE")?;
    fs::write(root.join("guide.md"), "zero rejected")?;
    let roots = WorkspaceRoots::open(root, state, &[])?;
    Ok((dir, roots))
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let mode = Mode::parse()?;
    let (dir, roots) = sample()?;
    let result = locate(&dir.path().join("state"), &roots, mode).await;
    roots.try_release().map_err(|(e, _)| e)?;
    dir.close()?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", result?)?;
    Ok(out.flush()?)
}
