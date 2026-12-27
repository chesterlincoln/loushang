//! 盘点中排入后续工作、纠正计量单位，撤回过时的另一条纠正。
#[path = "../shift.rs"]
pub mod shift;
use loushang::{
    agent::{self, Exit},
    ai::{Cancellation, Message},
};
use shift::{Desk, Gate, Item::*, LIMIT};
use std::io::{self, Write};

fn enqueue(gate: &Gate) -> io::Result<()> {
    let mut inbox = gate
        .inbox
        .lock()
        .map_err(|_| io::Error::other("无法核对队列"))?;
    for item in [Next, Old, Unit, Notice] {
        inbox
            .offer(item)
            .map_err(|_| io::Error::other("投递被拒绝"))?;
    }
    if !inbox.withdraw(Old) {
        return Err(io::Error::other("过时的纠正已不可撤回"));
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let gate = Gate::default();
    let mut host = Desk::new(&gate);
    let cancel = Cancellation::new();
    let report = {
        let run = agent::run(&mut host, LIMIT, cancel.clone());
        tokio::pin!(run);
        tokio::select! {
            done=&mut run=>return Err(io::Error::other(format!("查询未等到输入 {done:?}"))),
            _=gate.entered.notified()=>{}
        }
        let submitted = enqueue(&gate);
        if submitted.is_ok() {
            gate.release.notify_one();
        } else {
            cancel.cancel();
        }
        let done = run.await;
        submitted?;
        done
    };
    if report.exit != Exit::Complete {
        return Err(io::Error::other(format!("请核对未结输入 {report:?}")));
    }
    let mut out = io::stdout().lock();
    for message in &host.log.messages {
        if let Message::Assistant(answer) = message
            && answer.calls.is_empty()
        {
            writeln!(out, "{}", answer.text)?;
        }
    }
    out.flush()
}
