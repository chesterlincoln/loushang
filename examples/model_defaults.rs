//! Compare configured defaults with an explicit per-call override, offline.
use loushang::ai::{Adapter, Catalog, Context, Generation, HttpAdapter, Request};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::from_json(include_str!("../data/route.json"))?;
    let model = catalog.resolve("lab/editor")?;
    let defaults = model.defaults();
    println!(
        "{} → {}，建议上下文 {}，默认温度 {}",
        model.id(),
        model.upstream_id(),
        defaults
            .context_window
            .unwrap_or(model.capabilities().context_window),
        defaults
            .temperature
            .map_or_else(|| "未指定".into(), |v| v.to_string())
    );
    let preview = HttpAdapter::api_key(model, "offline-only")?;
    for limit in [None, Some(256)] {
        let request = preview.prepare(Request {
            model,
            context: &Context::user("概括这次变更"),
            generation: &Generation {
                max_output_tokens: limit,
                ..Generation::default()
            },
            streaming: false,
            schema: None,
        })?;
        let body = &request["body"];
        println!(
            "离线预览，模型 {}，输出上限 {}",
            body["model"], body["max_tokens"]
        );
    }
    Ok(())
}
