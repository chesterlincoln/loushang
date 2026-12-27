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
    fs::write(src.join("order.rs"), "let n = 2;\nquote_total(n);\n")?;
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
        for at in file.locations() {
            let lines = search.read_lines(file, at.line..=at.line, &stop)?;
            roots.verify()?;
            writeln!(out, "{}:{}  {:?}", file.path(), at.line, lines.text())?;
        }
    }
    out.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (repo, state) = project()?;
    let roots = WorkspaceRoots::open(repo.path(), state.path(), &[])?;
    let tree = env::args().nth(1).unwrap_or_else(|| "src".into());
    let result = locate(&roots, &tree);
    roots.try_release().map_err(|(err, _)| err)?;
    result
}
