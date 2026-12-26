//! Preview a project's requested model change without reading credentials or connecting.
use loushang::ai::CatalogLayers;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let personal = include_str!("../data/lab.json");
    let project = personal.replace("inference.example.org", "project.example.org");
    let defaults = CatalogLayers {
        user: &[personal],
        project: &[],
    };
    let mut snapshot = defaults.build()?;
    let chosen = snapshot.resolve("lab/writer")?.id().clone();
    let local = CatalogLayers {
        project: &[&project],
        ..defaults
    };
    println!("个人配置：{}", snapshot.get(&chosen)?.base_url());
    // A malformed refresh keeps the last valid project binding. Removal is explicit.
    for candidate in [
        local.build(),
        CatalogLayers {
            project: &["{}"],
            ..defaults
        }
        .build(),
        defaults.build(),
    ] {
        match candidate {
            Ok(next) => snapshot = next,
            Err(error) => eprintln!("刷新失败，保留上次目录：{error}"),
        }
        let route = snapshot.get(&chosen)?;
        println!(
            "{} · {:?} · {}",
            route.id(),
            route.source(),
            route.base_url()
        );
    }
    Ok(())
}
