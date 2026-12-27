//! 第三方宿主的合成目录与独立授权清单，不读取本机设置。
use first_choice::{Grant, Settings};
use loushang::ai::{CatalogLayers, Model, ModelId, Protocol};

pub const USER: &str = "deepseek:openai-completions:deepseek-flash";
pub const PROJECT: &str = "deepseek:openai-completions:deepseek-v4-pro";
pub const DRAFT: &str = "lab:west:writer";

pub fn settings(protocol: Protocol, project: bool) -> Result<Settings, Box<dyn std::error::Error>> {
    let declaration = r#"{"bindings":[{
        "id":"lab:west:writer","displayName":"Writer",
        "baseUrl":"https://mock.example.org/v1","protocol":"PROTOCOL",
        "capabilities":{"contextWindow":8192,"input":["text"],"output":["text"],
        "stream":true,"toolUse":false,"reasoning":true,"reasoningEfforts":["low","high"],
        "structuredOutput":false,"attachment":false,"temperature":false}
    }]}"#
        .replace("PROTOCOL", &protocol.to_string());
    Ok(Settings {
        models: CatalogLayers {
            user: &[&declaration],
            project: &[],
        }
        .build_with_origins()?,
        user: USER.parse::<ModelId>()?,
        project: project.then(|| PROJECT.parse()).transpose()?,
    })
}

pub fn grant(model: &Model, alias: &str, url: &str) -> Grant {
    Grant {
        model: model.clone(),
        account: alias.into(),
        url: url.into(),
    }
}
