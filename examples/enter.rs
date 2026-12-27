//! 一个主体在私有夹具中已获准本地读取 src 下所有 rs 文件。无命令或外发。
use loushang::{
    hosting::{Cancellation, Error, WorkspaceRoots, discovery::Query},
    local::Registration,
    production::coding::project::Project,
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
};

fn locate(roots: &WorkspaceRoots) -> Result<bool, Error> {
    let task = Project::open(roots, "总额为什么是零？")?;
    let source = task.analysis("src", &["rs"])?;
    let stop = Cancellation::new();
    let results = source.inspect(Query::Literal("total()"), &stop)?;
    let [file] = results.files() else {
        return Err(Error::Conflict);
    };
    if results.has_omissions() || file.path() != "src/sum.rs" {
        return Err(Error::Conflict);
    }
    let [hit] = file.locations() else {
        return Err(Error::Conflict);
    };
    let line = source.read_lines(file, hit.line..=hit.line, &stop)?;
    Ok(hit.line == 2 && line.text().trim_end() == "fn total() -> u32 { 0 }")
}

fn example_repo() -> Result<(tempfile::TempDir, Registration), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let repo = home.path().join("shop");
    let state = home.path().join("private");
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    fs::create_dir_all(repo.join("src"))?;
    fs::write(
        repo.join("src/sum.rs"),
        "// sales\nfn total() -> u32 { 0 }\n",
    )?;
    let entry = Registration::open(&repo, &state, &[])?;
    Ok((home, entry))
}

fn confirm(entry: &mut Registration) -> Result<(), Box<dyn std::error::Error>> {
    let first = entry.visit();
    let result = entry.with_roots(first, || true, locate);
    entry.close(first)?;
    if !result? {
        return Err("未能核实总额来源".into());
    }
    let next = entry.reopen(first)?;
    entry.close(next)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (_home, mut entry) = example_repo()?;
    confirm(&mut entry)?;
    let mut out = io::stdout().lock();
    writeln!(out, "src/sum.rs 第 2 行固定返回 0。")?;
    writeln!(out, "原项目已重开并关闭。仅本地读取。")?;
    Ok(out.flush()?)
}
