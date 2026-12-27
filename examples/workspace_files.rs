//! Synthetic private workspace with a fixed, trusted local policy.
use loushang::hosting::{
    Cancellation, Grant, Workspace,
    discovery::{Discovery, Found, Location, Query, Report},
    edit::Replacement,
};
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let writable = match env::var("READER_ROLE").as_deref() {
        Ok("editor") => true,
        Ok("reviewer") | Err(env::VarError::NotPresent) => false,
        _ => return Err("未知身份".into()),
    };
    let project = tempfile::tempdir()?;
    fs::create_dir(project.path().join("config"))?;
    fs::write(
        project.path().join("config/rules.toml"),
        "# 用户本地设置\ndays = 7\n",
    )?;
    review(project.path(), writable)?;
    project.close()?;
    Ok(())
}

fn review(project: &Path, writable: bool) -> Result<()> {
    let cancel = Cancellation::new();
    let scope = Discovery::open(project, "config", &["toml"])?;
    let matches = scope.inspect(Query::Literal("days = 7"), &cancel)?;
    let (hit, location) = single_rule(&matches)?;
    let project_files = Workspace::open_files(
        project,
        vec![Grant {
            path: hit.path().into(),
            writable,
        }],
    )?;
    let body = scope.read(hit, &cancel)?;
    if body != project_files.read(hit.path())? || project_files.can_check() {
        return Err("重新核对输入和权限".into());
    }
    present(&project_files, hit.path(), location, &body, &cancel)
}

fn single_rule(matches: &Report) -> Result<(&Found, &Location)> {
    let [hit] = matches.files() else {
        return Err("请先核对候选文件".into());
    };
    if matches.has_omissions() || hit.path() != "config/rules.toml" {
        return Err("请重新核对范围".into());
    }
    let [location] = hit.locations() else {
        return Err("请先核对匹配位置".into());
    };
    Ok((hit, location))
}

fn present(
    files: &Workspace,
    path: &str,
    location: &Location,
    body: &str,
    cancel: &Cancellation,
) -> Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "借阅规则在第 {} 行。未配置验证程序。", location.line)?;
    if files.writable(path) {
        let source = files.edit_source(path, cancel)?;
        if body != source.text() {
            return Err("文件已变化，请重新定位".into());
        }
        let proposal = files.plan_edit(
            &source,
            &[Replacement {
                byte: location.byte,
                expected: "days = 7",
                text: "days = 14",
            }],
            cancel,
        )?;
        writeln!(out, "等待批准，尚未写入。\n{}", proposal.preview())?;
    } else {
        writeln!(out, "只读查看，未申请写入。")?;
    }
    Ok(())
}
