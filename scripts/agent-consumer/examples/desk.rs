//! 先完成只读查询，交接时只把工单带到下一次驱动。
use desk::{Clerk, Mode, Probe, Ticket};
use loushang::{
    agent::{self, Exit, Limits},
    ai::{Cancellation, Message},
};
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let mut ticket = Ticket::new("查库存");
    let mut out = io::stdout().lock();
    // 已核准两轮、一次查询。每段给一轮，第二段没有工具余额。
    for tools in [1, 0] {
        let mut io = Probe::new(Mode::Open);
        let report = agent::run(
            &mut Clerk {
                ticket: &mut ticket,
                io: &mut io,
            },
            Limits { turns: 1, tools },
            Cancellation::new(),
        )
        .await;
        if !io.released() {
            return Err(io::Error::other("模型适配器仍被占用"));
        }
        let messages = ticket.messages();
        match (tools, report.exit, messages.last()) {
            (1, Exit::Budget, Some(Message::Tool { failed: false, .. })) => {
                writeln!(out, "查询结果已记入工单，剩一轮答复")?;
            }
            (0, Exit::Complete, Some(Message::Assistant(answer))) => {
                writeln!(out, "{}", answer.text)?;
            }
            (_, exit, _) => return Err(io::Error::other(format!("暂停并核对工单 {exit:?}"))),
        }
    }
    out.flush()
}
