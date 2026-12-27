//! 演练一份合成工作，不调用外部模型。如何登记原意图与核权见配套 desk.rs。
#[path = "../demo/desk.rs"]
mod desk;

use desk::{Mode, ResultBox, exercise};
use loushang::production::handoff::Status;
use std::io::{self, Write};

fn main() -> ResultBox {
    let mode = match std::env::args_os().nth(1) {
        None => Mode::Complete,
        Some(value) => match value.to_str() {
            Some("count") => Mode::Complete,
            Some("lost") => Mode::LostConfirm,
            Some("closed") => Mode::LostAuthority,
            Some("follow") => Mode::FollowUp,
            Some("result") => Mode::LostResult,
            Some("silent") => Mode::MissingNotice,
            _ => return Err("使用 count、lost、closed、follow、result 或 silent".into()),
        },
    };
    let review = exercise(mode)?;
    if !review.controls {
        return Err("写者状态异常，停止操作".into());
    }
    let mut out = io::stdout().lock();
    show_attempts(&review, &mut out)?;
    report(&review, &mut out)
}

fn show_attempts(review: &desk::Review, out: &mut impl Write) -> ResultBox {
    for (row, state) in review.book.attempts().iter().zip(&review.status) {
        let at = review
            .history
            .position(row.before().count + 1)
            .ok_or("缺少原记录")?;
        let record = review.history.read(at)?;
        if record.site() != row.sample().site.id() {
            return Err("原记录不符".into());
        }
        let label = match state {
            Status::Confirmed => "准备已确认",
            Status::Visible => "可见但缺确认",
            Status::IntentOnly => "只有意图",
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
fn report(review: &desk::Review, out: &mut impl Write) -> ResultBox {
    let answered = review.replies.iter().flatten().max().copied().unwrap_or(0);
    writeln!(
        out,
        "已核报告 {} 份，离线调用 {} 次",
        review.notices.reported, review.sent
    )?;
    writeln!(out, "最后关联答复位置 {answered}")?;
    use loushang::harness::model_input::gate::Fault;
    let n = &review.notices;
    writeln!(out, "缺失 {} 份，冲突 {} 份", n.missing, n.conflict)?;
    let stop = match review.fault {
        Some(Fault::Confirm(_)) => Some("独立确认失败"),
        Some(Fault::Intent(_)) => Some("意图登记被拒绝"),
        Some(_) => Some("准备记录异常"),
        None if review.exit.is_err() => Some("未收到运行结果"),
        None if review.follow != 0 => Some("已收录追问，未授权发送"),
        None if review.exit != Ok(loushang::agent::Exit::Complete) => Some("任务未完成"),
        None if n.missing + n.conflict != 0 => Some("报告不完整"),
        None => None,
    };
    if let Some(reason) = stop {
        writeln!(out, "{reason}，停止操作")?;
        writeln!(out, "核实原单，勿重发")?;
    }
    writeln!(out, "仅核本机准备，未证实远端接收")?;
    out.flush()?;
    Ok(())
}
