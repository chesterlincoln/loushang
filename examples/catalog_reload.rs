//! 在同一个进程中刷新已限读的目录。仅打印本例固定的地址，不请求模型。
use loushang::{
    ai::{CatalogLayers, Declaration, LayeredCatalog, ModelId},
    apphost::catalog::{BatchLimits, Rejection, ReloadError, reload},
    foundation::json::Limits,
};
use std::io::{self, Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn show(out: &mut impl Write, action: &str, active: &LayeredCatalog, id: &ModelId) -> Result<()> {
    let model = active.catalog().get(id)?;
    write!(out, "{action}后使用 {}，来源顺序", model.base_url())?;
    for at in active.origins(id) {
        write!(out, " {at}")?;
    }
    writeln!(out)?;
    Ok(())
}

fn try_invalid_update(
    out: &mut impl Write,
    active: &mut LayeredCatalog,
    project: &str,
    user: &str,
    limits: BatchLimits,
) -> Result<()> {
    let broken = CatalogLayers {
        project: &[project, "{\n  \"version\": 2}"],
        user: &[user],
    };
    match reload(active, &broken, limits) {
        Err(
            e @ ReloadError::Document {
                at: Declaration::Project(1),
                reason: Rejection::Format { .. },
            },
        ) => writeln!(out, "{e}，保留上次目录")?,
        Err(e) => return Err(e.into()),
        Ok(()) => return Err("错误文档被接受".into()),
    }
    Ok(())
}

fn main() -> Result<()> {
    let id: ModelId = "deepseek:openai-completions:deepseek-v4-pro".parse()?;
    let mut out = io::stdout().lock();
    demonstrate(&mut out, &id)?;
    out.flush()?;
    Ok(())
}

fn demonstrate(out: &mut impl Write, id: &ModelId) -> Result<()> {
    let user = include_str!("../data/lab.json").replace("lab:west:writer", &id.to_string());
    let project = user.replace("inference.", "project.");
    let mut active = CatalogLayers::default().build_with_origins()?;
    let limits = BatchLimits {
        documents: 4,
        bytes: 4096,
        document: Limits::default(),
    };
    let personal = CatalogLayers {
        user: &[&user],
        project: &[],
    };
    let both = CatalogLayers {
        project: &[&project],
        ..personal
    };
    reload(&mut active, &both, limits)?;
    show(out, "载入", &active, id)?;

    try_invalid_update(out, &mut active, &project, &user, limits)?;
    show(out, "更新", &active, id)?;
    for (action, layers) in [
        ("移除项目配置", personal),
        ("移除用户配置", CatalogLayers::default()),
    ] {
        reload(&mut active, &layers, limits)?;
        show(out, action, &active, id)?;
    }
    Ok(())
}
