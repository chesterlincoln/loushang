//! Offline host. Only the current owner keeps the approved credential active.
use loushang::ai::*;
use std::{
    error::Error,
    io::{self, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
    time::Instant,
};

struct Grant {
    model: Model,
    url: &'static str,
    account: &'static str,
    key: &'static str,
    revoked: AtomicBool,
    expires: Instant,
}

fn bind(grant: &Arc<Grant>) -> Result<impl Adapter + use<>, CallError> {
    let current = Arc::downgrade(grant);
    HttpAdapter::api_key(&grant.model, grant.key)?.with_authorization(
        grant.account,
        move |m, url, id| {
            current.upgrade().is_some_and(|g| {
                !g.revoked.load(SeqCst)
                    && Instant::now() < g.expires
                    && m == &g.model
                    && url == g.url
                    && id == g.account
            })
        },
    )
}

fn preview(bound: &impl Adapter, model: &Model) -> Result<(), CallError> {
    bound
        .prepare(Request {
            model,
            context: &Context::user("ping"),
            streaming: false,
            generation: &Generation::default(),
            schema: None,
        })
        .map(|_| ())
}

fn demonstrate(model: &Model, out: &mut impl Write) -> Result<(), Box<dyn Error>> {
    let approve = |key| {
        Arc::new(Grant {
            model: model.clone(),
            url: "https://api.deepseek.com/chat/completions",
            account: "blue",
            key,
            revoked: AtomicBool::new(false),
            expires: Instant::now() + std::time::Duration::from_secs(60),
        })
    };
    let owner = approve("demo-one");
    let previous = bind(&owner)?;
    preview(&previous, model)?;
    owner.revoked.store(true, SeqCst);
    let replacement = approve("demo-two");
    if preview(&previous, model) != Err(CallError::Authentication) {
        return Err("旧授权未按预期拒绝".into());
    }
    writeln!(out, "已撤销旧授权，旧请求被拒。")?;
    let current = bind(&replacement)?;
    preview(&current, model)?;
    writeln!(out, "新授权通过请求预检。仅离线预览，未发送。")?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut out = io::stdout().lock();
    let catalog = Catalog::builtin()?;
    let model = catalog.resolve("deepseek:openai-completions:deepseek-v4-pro")?;
    demonstrate(model, &mut out)?;
    out.flush()?;
    Ok(())
}
