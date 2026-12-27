//! 本地合成项目。宿主已获准查找所选目录中的全部 rs 文本。
use loushang::hosting::{
    Cancellation, Error, WorkspaceRoots,
    discovery::{Discovery, Query, Report},
};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
};

fn project() -> std::io::Result<(tempfile::TempDir, tempfile::TempDir)> {
    let project = tempfile::tempdir()?;
    let state = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let src = project.path().join("src");
    fs::create_dir(&src)?;
    fs::write(project.path().join("note.txt"), "not source")?;
    fs::write(
        src.join("order.rs"),
        "let n = 2;\nquote_total(n) + quote_total(n);\n",
    )?;
    fs::write(state.path().join("history.rs"), "quote_total(secret);")?;

    Ok((project, state))
}

fn find(
    roots: &WorkspaceRoots,
    search: &Discovery,
    stop: &Cancellation,
) -> Result<Report, Box<dyn std::error::Error>> {
    let result = search.inspect(Query::Literal("quote_total"), stop);
    if matches!(result, Err(Error::Limit)) {
        writeln!(io::stderr(), "检索不完整，请缩小范围后重试")?;
    }
    let report = result?;
    roots.verify()?;
    if report.has_omissions() {
        writeln!(
            io::stderr(),
            "检索不完整，省略原因 {:?}",
            report.omissions()
        )?;
    }
    Ok(report)
}

fn locate(roots: &WorkspaceRoots, tree: &str) -> Result<(), Box<dyn std::error::Error>> {
    let search = roots.discovery(tree, &["rs"])?;
    let stop = Cancellation::new();
    let report = find(roots, &search, &stop)?;
    let mut out = io::stdout().lock();
    for file in report.files() {
        for hits in file.locations().chunk_by(|a, b| a.line == b.line) {
            let line = hits[0].line;
            let lines = search.read_lines(file, line..=line, &stop)?;
            roots.verify()?;
            writeln!(out, "{}:{}  {:?}", file.path(), line, lines.text())?;
        }
    }
    out.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let tree = args
        .next()
        .unwrap_or_else(|| "src".into())
        .into_string()
        .map_err(|_| "目录参数须为 UTF-8")?;
    if args.next().is_some() {
        return Err("仅接受一个目录参数".into());
    }
    let (repo, state) = project()?;
    let roots = WorkspaceRoots::open(repo.path(), state.path(), &[])?;
    let result = locate(&roots, &tree);
    roots.try_release().map_err(|(err, _)| err)?;
    result
}
