//! Preview a model replacement, recover from a bad refresh and explicitly remove overrides.
use loushang::ai::{CatalogError, CatalogLayers, ModelSource};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let id = "deepseek:openai-completions:deepseek-v4-pro";
    let user_json = include_str!("../data/lab.json").replace("lab:west:writer", id);
    let project_json = user_json.replace("inference.", "project.");
    let user = CatalogLayers {
        user: &[&user_json],
        project: &[],
    };
    let preview = |text: &str| {
        CatalogLayers {
            project: &[text],
            ..user
        }
        .build()
    };
    let mut current = preview(&project_json)?;
    let selected = current.resolve(id)?.clone();

    // A positional declaration cannot replace the active project route.
    let broken = project_json.replace("\"displayName\":", "\"defaults\":[],\"displayName\":");
    match preview(&broken) {
        Err(CatalogError::InvalidData { line, column }) => println!(
            "项目声明第 {line} 行第 {column} 列格式有误，继续保留 {:?}",
            current.get(selected.id())?.source()
        ),
        Err(error) => return Err(error.into()),
        Ok(_) => return Err("误收 defaults 数组".into()),
    }
    let corrected = broken.replace("\"defaults\":[]", "\"defaults\":{}");
    for (candidate, expected) in [
        (preview(&corrected), ModelSource::Project),
        (user.build(), ModelSource::User),
        (CatalogLayers::default().build(), ModelSource::Builtin),
    ] {
        current = candidate?;
        let route = current.get(selected.id())?;
        assert_eq!(route.source(), expected);
        println!(
            "{} · {:?} · {}",
            route.id(),
            route.source(),
            route.base_url()
        );
    }
    Ok(())
}
