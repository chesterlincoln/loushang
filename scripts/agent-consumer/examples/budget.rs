use desk::budget::{Plan, Ticket};
use loushang::agent::{Exit, Failure, Limits};
use std::io::{self, Write};

fn awaiting_ink(ticket: &Ticket) -> bool {
    ticket.proposed() == ["paper", "ink", "pen"]
        && ticket.dispatched() == ["paper", "ink"]
        && ticket.receipts() == [("paper", "纸有货", false)]
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    let mut ticket = Ticket::new(Limits { turns: 2, tools: 3 });
    if !matches!(ticket.drive(2, Plan::Lost).await, Ok(r) if r.exit == Exit::Failed(Failure::Unresolved))
        || !awaiting_ink(&ticket)
    {
        return Err(io::Error::other("未能确认失联位置"));
    }
    writeln!(out, "纸已查，墨待核，笔未派发")?;
    ticket
        .reconcile()
        .map_err(|_| io::Error::other("核对未完成"))?;
    let Some(left) = ticket.remaining() else {
        return Err(io::Error::other("余额未明"));
    };
    writeln!(out, "核实后剩 {} 轮，{} 次工具", left.turns, left.tools)?;
    if !matches!(ticket.drive(left.turns, Plan::Normal).await, Ok(r) if r.exit == Exit::Complete)
        || ticket.executed() != ["paper", "ink"]
    {
        return Err(io::Error::other("续答失败"));
    }
    writeln!(
        out,
        "{}",
        ticket.answer().ok_or_else(|| io::Error::other("缺答复"))?
    )
}
