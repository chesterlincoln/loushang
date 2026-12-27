//! 演练一份合成工作，不调用外部模型。如何登记原意图与核权见配套 desk.rs。
#[path = "../scripts/record-consumer/desk.rs"]
mod desk;

use desk::{Mode, ResultBox, exercise};
use loushang::harness::model_input::gate::{Fault, Refusal};
use loushang::production::handoff::Status;
use std::io::{self, Write};

fn main() -> ResultBox {
    let mut args = std::env::args_os().skip(1);
    let mode = match args.next() {
        None => Mode::Complete,
        Some(arg) => scenario(&arg)?,
    };
    if args.next().is_some() {
        return Err("一次只演练一个场景".into());
    }
    let review = exercise(mode)?;
    if !review.controls {
        return Err("写者状态异常，停止操作".into());
    }
    let mut out = io::stdout().lock();
    show_attempts(&review, &mut out)?;
    report(&review, &mut out)
}

fn scenario(arg: &std::ffi::OsStr) -> ResultBox<Mode> {
    let modes = [
        ("count", Mode::Complete),
        ("pending", Mode::Interrupted),
        ("lost", Mode::LostConfirm),
        ("closed", Mode::LostAuthority),
        ("follow", Mode::FollowUp),
        ("result", Mode::LostResult),
        ("intent", Mode::IntentOnly),
        ("silent", Mode::MissingNotice),
    ];
    modes
        .into_iter()
        .find(|(name, _)| arg == *name)
        .map(|(_, mode)| mode)
        .ok_or_else(|| "使用 count、lost、closed、follow、result、intent、silent 或 pending".into())
}

fn show_attempts(review: &desk::Review, out: &mut impl Write) -> ResultBox {
    for (row, state) in review.book.attempts().iter().zip(&review.status) {
        let label = if matches!(state, Status::IntentOnly) {
            "只有意图"
        } else {
            verify_record(review, row)?;
            if matches!(state, Status::Confirmed) {
                "准备已确认"
            } else {
                "可见但缺确认"
            }
        };
        writeln!(
            out,
            "第{}轮 第{}次 {label}",
            row.sample().round,
            row.number()
        )?;
    }
    Ok(())
}
fn verify_record(review: &desk::Review, row: &loushang::production::handoff::Attempt) -> ResultBox {
    let at = review
        .history
        .position(row.before().count + 1)
        .ok_or("缺少原记录")?;
    if review.history.read(at)?.site() != row.sample().site.id() {
        return Err("原记录不符".into());
    }
    Ok(())
}

fn usage(review: &desk::Review, out: &mut impl Write) -> ResultBox {
    if let Some((turns, tools)) = review.budget {
        writeln!(out, "模型轮次 {turns}，工具次数 {tools}")?;
    } else {
        writeln!(out, "额度待核，勿追加")?;
    }
    Ok(())
}
fn report(review: &desk::Review, out: &mut impl Write) -> ResultBox {
    usage(review, out)?;
    summary(review, out)?;
    if !review.reopened {
        writeln!(out, "会话未收尾，未重开，请按原会话核查中断")?;
    }
    if let Some(reason) = stopped(review) {
        writeln!(out, "{reason}，停止操作\n核实原单，勿重发")?;
    }
    writeln!(out, "仅核本机准备，未证实远端接收")?;
    out.flush()?;
    Ok(())
}

fn summary(review: &desk::Review, out: &mut impl Write) -> ResultBox {
    let answered = review.replies.iter().flatten().max().copied().unwrap_or(0);
    writeln!(
        out,
        "已核报告 {} 份，离线调用 {} 次",
        review.notices.reported, review.sent
    )?;
    writeln!(out, "最后关联答复位置 {answered}")?;
    let n = &review.notices;
    writeln!(out, "缺失 {} 份，冲突 {} 份", n.missing, n.conflict)?;
    Ok(())
}

fn describe(fault: Fault) -> &'static str {
    match fault {
        Fault::Confirm(_) => "独立确认失败",
        Fault::Intent(Refusal::Policy) => "意图登记被拒绝",
        Fault::Intent(_) => "意图登记结果待核",
        _ => "准备记录异常",
    }
}

fn stopped(review: &desk::Review) -> Option<&'static str> {
    let n = &review.notices;
    match review.fault {
        Some(fault) => Some(describe(fault)),
        None if review.exit.is_err() => Some("未收到运行结果"),
        None if review.follow != 0 => Some("已收录追问，未授权发送"),
        None if review.exit != Ok(loushang::agent::Exit::Complete) => Some("任务未完成"),
        None if n.missing + n.conflict != 0 => Some("报告不完整"),
        None => None,
    }
}
