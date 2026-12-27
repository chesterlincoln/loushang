//! 模拟用户拒绝、重试与换号。仅显示约定的合成值。
use first_choice::{Choice, Host, Origin};
use loushang::ai::{ModelSource, Protocol, Reasoning, ResolvedReasoning};
use reader::{DRAFT, grant, settings};
use std::io::{self, Write};

fn show(out: &mut impl Write, choice: &Choice) -> Result<(), Box<dyn std::error::Error>> {
    let origin = match choice.origin {
        Origin::User => "用户默认",
        Origin::Project => "项目默认",
        Origin::Draft => "草稿",
    };
    let source = match choice.model.source() {
        ModelSource::Builtin => "内置",
        ModelSource::Project => "项目层",
        ModelSource::User => "用户层",
        ModelSource::Explicit => "显式声明",
        _ => return Err("无法确认模型来源".into()),
    };
    let level = match &choice.effective {
        ResolvedReasoning::ProviderDefault => "未显式指定（由服务决定）",
        ResolvedReasoning::Disabled => "关闭",
        ResolvedReasoning::Enabled { effort: None } => "开启（未指定强度）",
        ResolvedReasoning::Enabled {
            effort: Some(level),
        } => level,
        _ => return Err("无法确认推理档位".into()),
    };
    writeln!(out, "第 {} 版    账号 {}", choice.version, choice.account)?;
    writeln!(out, "选择来源  {origin}")?;
    writeln!(out, "模型声明  {source}")?;
    writeln!(out, "模型      {}", choice.model.id())?;
    writeln!(out, "协议      {}", choice.model.protocol())?;
    writeln!(out, "推理档位  {level}")?;
    writeln!(out, "接收地址")?;
    writeln!(out, "{}", choice.url)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::stdout().lock();
    let settings = settings(Protocol::OpenAiCompletions, true)?;
    writeln!(out, "项目默认")?;
    writeln!(out, "{}", settings.pick(None)?.0.id())?;
    let model = settings.models.catalog().resolve(DRAFT)?.clone();
    let url = "https://mock.example.org/v1/chat/completions";
    let mut host = Host::new(settings);
    host.authorize(grant(&model, "Blue", url));
    let propose = |host: &mut Host| {
        host.preview(
            Some(model.id()),
            Reasoning::Effort("high".into()),
            "检查发布条件",
        )
    };
    let draft = propose(&mut host)?;
    host.reject(draft)?;
    writeln!(out, "已拒绝，未提交。重新预览同一份草稿")?;
    let preview = propose(&mut host)?;
    show(&mut out, preview.choice())?;
    let (ticket, preference) =
        host.confirm(preview, |_| Err(io::ErrorKind::PermissionDenied.into()))?;
    let chosen = host.current().ok_or("没有确认记录")?;
    writeln!(out, "本次已确认 {}", chosen.model.id())?;
    if let Err(reason) = preference {
        writeln!(out, "默认偏好未保存（{reason:?}）")?;
    }
    let mut inbox = Vec::new();
    host.start_first(ticket, |item| inbox.push(item))?;
    host.authorize(grant(&model, "Gold", url));
    let change = host.preview(Some(model.id()), Reasoning::Default, "复核发布清单")?;
    show(&mut out, change.choice())?;
    let (_unused, saved) = host.confirm(change, |_| Ok(()))?;
    saved.map_err(io::Error::from)?;
    let [first] = inbox.as_slice() else {
        return Err("模拟收件数异常".into());
    };
    writeln!(out, "内存首发 1 次，账号 {}", first.account)?;
    writeln!(
        out,
        "当前确认的账号 {}",
        host.current().ok_or("没有确认记录")?.account
    )?;
    out.flush()?;
    Ok(())
}
