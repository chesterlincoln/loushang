//! Synthetic private workspace with a fixed, trusted local policy.
use loushang::hosting::{
    Cancellation, Grant, Workspace,
    discovery::{Discovery, Query},
    edit::Replacement,
};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    let cancel = Cancellation::new();
    let scope = Discovery::open(project.path(), "config", &["toml"])?;
    let matches = scope.inspect(Query::Literal("days = 7"), &cancel)?;
    let [hit] = matches.files() else {
        return Err("请先核对候选文件".into());
    };
    if matches.has_omissions() || hit.path() != "config/rules.toml" {
        return Err("请重新核对范围".into());
    }
    let [location] = hit.locations() else {
        return Err("请先核对匹配位置".into());
    };
    let project_files = Workspace::open_files(
        project.path(),
        vec![Grant {
            path: hit.path().into(),
            writable,
        }],
    )?;
    let body = scope.read(hit, &cancel)?;
    if body != project_files.read(hit.path())? || project_files.can_check() {
        return Err("重新核对输入和权限".into());
    }
    println!("借阅规则在第 {} 行。未配置验证程序。", location.line);
    if writable {
        let source = project_files.edit_source(hit.path(), &cancel)?;
        if body != source.text() {
            return Err("文件已变化，请重新定位".into());
        }
        let proposal = project_files.plan_edit(
            &source,
            &[Replacement {
                byte: location.byte,
                expected: "days = 7",
                text: "days = 14",
            }],
            &cancel,
        )?;
        println!("等待批准，尚未写入。\n{}", proposal.preview());
    } else {
        println!("只读查看，未申请写入。");
    }
    project.close()?;
    Ok(())
}
