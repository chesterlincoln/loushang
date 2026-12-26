//! Inspect a selected route offline, without opening any credentials.
use loushang::ai::{Authentication, Catalog};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let catalog = Catalog::builtin()?.with_json(include_str!("../data/lab.json"))?;
    let mut ids: Vec<_> = std::env::args().skip(1).collect();
    if ids.is_empty() {
        ids = [
            "baidu-qianfan/ernie-5.1",
            "openai:coding-responses:gpt-6.3-astra",
            "lab/writer",
        ]
        .map(String::from)
        .into();
    }
    println!("仅显示声明，未读取凭证。发送前须确认账号、目的地与授权。");
    for id in ids {
        let model = catalog.resolve(&id)?;
        let how = match model.authentication() {
            Authentication::ApiKey { variables, .. } => {
                format!("API Key，依次检查 {}", variables.join("、"))
            }
            Authentication::OAuthBearer => "由宿主提供 OAuth 令牌".into(),
            Authentication::Explicit => "调用时显式提供凭证".into(),
            _ => return Err("请检查新版认证说明".into()),
        };
        println!("{} → {} · {how}", model.id(), model.base_url());
    }
    Ok(())
}
