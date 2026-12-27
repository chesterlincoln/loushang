//! 受信宿主提供登记和用户批准的本地查找范围。正文只在本机使用。
use loushang::{
    hosting::{Cancellation, WorkspaceRoots, discovery::Query},
    production::coding::project::Project,
};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
};

type Error = Box<dyn std::error::Error>;

fn sample() -> Result<(tempfile::TempDir, WorkspaceRoots), Error> {
    let home = tempfile::tempdir()?;
    let repo = home.path().join("project");
    let state = home.path().join("private");
    fs::create_dir_all(repo.join("src"))?;
    fs::DirBuilder::new().mode(0o700).create(&state)?;
    fs::write(repo.join("src/total.rs"), "fn total() -> u32 { 0 }")?;
    let roots = WorkspaceRoots::open(&repo, state, &[])?;
    Ok((home, roots))
}

fn locate(task: &Project) -> Result<String, Error> {
    // 此例已批准 src 下所有 rs 文件供本地只读分析。
    let search = task.analysis("src", &["rs"])?;
    let cancel = Cancellation::new();
    let hits = search.inspect(Query::Literal("total"), &cancel)?;
    if hits.has_omissions() || hits.files().len() != 1 {
        return Err("查找范围需要核实".into());
    }
    let found = &hits.files()[0];
    let text = search.read(found, &cancel)?;
    if text == "fn total() -> u32 { 0 }" {
        Ok(found.path().to_owned())
    } else {
        Err("请重新检查源码".into())
    }
}

fn explain(task: &Project) -> Result<(), Error> {
    let path = locate(task)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", task.request())?;
    writeln!(out, "{path} 返回固定值 0。")?;
    writeln!(out, "只读分析。未运行检查，未发送内容。")?;
    out.flush()?;
    Ok(())
}

fn main() -> Result<(), Error> {
    let (home, roots) = sample()?;
    let task = Project::open(&roots, "为什么总额总是零？")?;
    explain(&task)?;
    drop(task);
    roots.try_release().map_err(|(e, _)| e)?;
    home.close()?;
    Ok(())
}
