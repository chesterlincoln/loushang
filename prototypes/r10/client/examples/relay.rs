//! 只显示合成材料。真实预览须在获准的私有界面中呈现。
use loushang::{ai::Reply, apphost::selection::Choice};
use relay::{Desk, Error, Preview, Retry, Review};
use reviewer::*;
use std::{
    io::{self, Write},
    sync::Arc,
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let personal = select(ADDRESS, "blue", false)?;
    let blue = personal.current().ok_or(Error::Target)?;
    let reply = original(&blue.model).await?;
    let inbox = Inbox::new(blue)?;
    let mut desk = Desk::default();
    let back = switch_back(&mut desk, blue, &reply, &inbox).await?;
    show(back.review())?;
    let ticket = desk.approve(back)?;
    let answer = desk.run(ticket, blue, source(&reply, 9)).await?;
    verify(&inbox, &answer)
}

async fn switch_back(
    desk: &mut Desk,
    blue: &Choice,
    reply: &Reply,
    inbox: &Arc<Inbox>,
) -> Result<Preview> {
    let plan = |d: &mut Desk| {
        d.preview(
            blue,
            source(reply, 9),
            QUESTION,
            Retry::Never,
            inbox.clone(),
        )
    };
    let initial = plan(desk)?;
    let queued = desk.approve(initial)?;
    let project = select(OTHER, "gold", false)?;
    let gold = project.current().ok_or(Error::Target)?;
    let draft = desk.preview(
        gold,
        source(reply, 9),
        QUESTION,
        Retry::Never,
        Inbox::new(gold)?,
    )?;
    desk.revoke();
    drop(draft);
    let back = plan(desk)?;
    if desk.run(queued, blue, source(reply, 9)).await != Err(Error::Stale) {
        return Err("原排队请求未被阻止".into());
    }
    Ok(back)
}

fn show(review: &Review) -> io::Result<()> {
    let mut out = io::stdout().lock();
    let choice = &review.choice;
    let loushang::ai::ResolvedReasoning::Enabled {
        effort: Some(effort),
    } = &choice.effective
    else {
        return Err(io::Error::other("未获得本例所需推理档位"));
    };
    let attempts = match review.retry {
        Retry::Never => "仅尝试一次",
        Retry::Once => "允许重试一次",
    };
    writeln!(
        out,
        "离线演示 · 模拟用户确认\n项目换址后已拒绝，回切旧票失效。\n重新确认 → {}\n账号 {} · {}\n{}",
        choice.model.id(),
        choice.account,
        choice.model.protocol(),
        choice.url
    )?;
    writeln!(out, "推理档位 {effort} · 选择版本 {}", choice.version)?;
    writeln!(
        out,
        "记录 {} · 版本 {}\n原文字节 {:?}，不含终点",
        review.entry, review.revision, review.bytes
    )?;
    writeln!(
        out,
        "助手摘录「{}」\n新问题「{}」\n{attempts}，另交本地记录器。",
        review.excerpt, review.question
    )?;
    out.flush()
}

fn verify(inbox: &Inbox, answer: &Reply) -> Result<()> {
    let log = inbox.log.lock().map_err(|_| "无法核对收件")?;
    if answer.text != "已核对" || log.received.len() != 1 || log.recorded.len() != 1 {
        return Err("请核对原调用，勿重发".into());
    }
    let mut out = io::stdout().lock();
    writeln!(out, "已核对。内存收件一次，未连网。")?;
    out.flush()?;
    Ok(())
}
