//! 模拟用户拒绝、重试与换号。仅显示约定的合成值。
use loushang::ai::{CatalogLayers, HttpAdapter, Model, ModelSource, Reasoning, ResolvedReasoning};
use loushang::apphost::selection::{Choice, Host, Origin, Preference, Settings, Ticket};

use std::io::{self, Write};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const URL: &str = "https://mock.example.org/v1/chat/completions";

fn show(out: &mut impl Write, choice: &Choice) -> Result<()> {
    if choice.origin != Origin::Draft || choice.model.source() != ModelSource::User {
        return Err("草稿或声明来源不符".into());
    }
    let level = match &choice.effective {
        ResolvedReasoning::ProviderDefault => "未显式指定（由服务决定）",
        ResolvedReasoning::Enabled {
            effort: Some(level),
        } => level,
        _ => return Err("推理档位与演示不符".into()),
    };
    writeln!(
        out,
        "第 {} 版    账号 {}\n选择来源  草稿\n模型声明  用户层",
        choice.version, choice.account
    )?;
    writeln!(
        out,
        "模型      {}\n协议      {}",
        choice.model.id(),
        choice.model.protocol()
    )?;
    writeln!(out, "推理档位  {level}\n接收地址\n{}", choice.url)?;
    Ok(())
}

fn settings() -> Result<Settings> {
    let user = r#"{"bindings":[{
        "id":"lab:west:writer","displayName":"Writer",
        "baseUrl":"https://mock.example.org/v1","protocol":"openai-completions",
        "capabilities":{"contextWindow":8192,"input":["text"],"output":["text"],
        "stream":true,"toolUse":false,"reasoning":true,"reasoningEfforts":["low","high"],
        "structuredOutput":false,"attachment":false,"temperature":false}
    }]}"#;
    Ok(Settings {
        models: CatalogLayers {
            user: &[user],
            project: &[],
        }
        .build_with_origins()?,
        user: "deepseek:openai-completions:deepseek-flash".parse()?,
        project: Some("deepseek:openai-completions:deepseek-v4-pro".parse()?),
    })
}

fn load(out: &mut impl Write) -> Result<(Settings, Model)> {
    let settings = settings()?;
    writeln!(out, "项目默认\n{}", settings.pick(None)?.0.id())?;
    let model = settings
        .models
        .catalog()
        .resolve("lab:west:writer")?
        .clone();
    Ok((settings, model))
}

fn retry(host: &mut Host, model: &Model, out: &mut impl Write) -> Result<Ticket> {
    // 固定受信输入，演示账号在本次本地操作内始终有效。
    host.authorize(
        HttpAdapter::api_key(model, "mock-blue")?,
        "Blue",
        URL,
        || true,
    )?;
    let propose = |host: &mut Host| {
        host.preview(
            Some(model.id()),
            Reasoning::Effort("high".into()),
            "检查发布条件",
        )
    };
    let draft = propose(host)?;
    host.reject(draft)?;
    writeln!(out, "已拒绝，未提交。重新预览同一份草稿")?;
    let preview = propose(host)?;
    show(out, preview.choice())?;
    Ok(host.confirm(preview)?)
}

fn admit(host: &mut Host, ticket: Ticket, out: &mut impl Write) -> Result<String> {
    let mut inbox = Vec::new();
    // 内存收件器代替唯一受理端。真实宿主须待持久提交成功才能返回 Ok。
    let saved = host.start_first(
        ticket,
        |draft| {
            inbox.push(draft.choice().account.clone());
            Ok(())
        },
        Some(&mut |_| Err(io::ErrorKind::PermissionDenied.into())),
    )?;
    writeln!(
        out,
        "本次已受理 {}",
        host.current().ok_or("没有确认记录")?.model.id()
    )?;
    if let Preference::Failed(reason) = saved {
        writeln!(out, "默认偏好未保存（{reason:?}）")?;
    }
    let [first] = inbox.as_slice() else {
        return Err("模拟收件数异常".into());
    };
    Ok(first.clone())
}

fn switch(host: &mut Host, model: &Model, out: &mut impl Write) -> Result<()> {
    host.authorize(
        HttpAdapter::api_key(model, "mock-gold")?,
        "Gold",
        URL,
        || true,
    )?;
    let change = host.preview(Some(model.id()), Reasoning::Default, "复核发布清单")?;
    show(out, change.choice())?;
    drop(host.confirm(change)?);
    Ok(())
}

fn main() -> Result<()> {
    let mut out = io::stdout().lock();
    let (settings, model) = load(&mut out)?;
    let mut host = Host::new(settings, 65_536);
    let ticket = retry(&mut host, &model, &mut out)?;
    let first = admit(&mut host, ticket, &mut out)?;
    switch(&mut host, &model, &mut out)?;
    let current = host.current().ok_or("没有确认记录")?;
    writeln!(
        out,
        "内存首发 1 次，账号 {first}\n当前确认的账号 {}",
        current.account
    )?;
    out.flush()?;
    Ok(())
}
