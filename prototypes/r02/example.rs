use loushang::{
    ai::CatalogLayers,
    apphost::catalog::{BatchLimits, ReloadError, reload},
    foundation::json::Limits,
};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = "deepseek:openai-completions:deepseek-v4-pro".parse()?;
    let user = include_str!("../data/lab.json").replace("lab:west:writer", &format!("{id}"));
    let project = user.replace("inference.", "project.");
    let mut active = CatalogLayers::default().build_with_origins()?;
    let limits = BatchLimits {
        documents: 4,
        bytes: 4096,
        document: Limits::default(),
    };
    let mut out = io::stdout().lock();
    for (action, user, project) in [
        ("载入", vec![user.as_str()], vec![project.as_str()]),
        (
            "更新",
            vec![user.as_str()],
            vec![project.as_str(), "{\n  \"version\": 2}"],
        ),
        ("移除项目配置", vec![user.as_str()], vec![]),
        ("移除用户配置", vec![], vec![]),
    ] {
        let layers = CatalogLayers {
            user: &user,
            project: &project,
        };
        match reload(&mut active, &layers, limits) {
            Err(e @ ReloadError::Document { .. }) if action == "更新" => {
                writeln!(out, "{e}，保留上次目录")?
            }
            Err(e) => return Err(e.into()),
            Ok(()) if action == "更新" => return Err("错误文档被接受".into()),
            Ok(()) => {}
        }
        let model = active.catalog().get(&id)?;
        write!(out, "{action}后使用 {}，来源顺序", model.base_url())?;
        for at in active.origins(&id) {
            write!(out, " {at}")?;
        }
        writeln!(out)?;
    }
    out.flush()?;
    Ok(())
}
