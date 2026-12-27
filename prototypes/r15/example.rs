//! 撤回一个库区的检查，继续等另一个库区交付。
use desk::{Audit, State::*, Zone::*};
use loushang::{agent::Exit, ai::Message};
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let (mut job, device) = Audit::new();
    let cancel = job.cancellation();
    device.permit.notify_one();
    let done = {
        let run = job.run();
        tokio::pin!(run);
        tokio::select! {
            done = &mut run => return Err(io::Error::other(format!("未进入等待 {done:?}"))),
            () = async {
                device.yield_both().await;
                device.waiting.notified().await;
            } => {}
        }
        // 设备依次确认东库已停止、西库已正常结束。
        if device.stop(East) != Ok(Stopping)
            || device.confirm(East) != Ok(Stopped)
            || device.confirm(West) != Ok(Read(4))
        {
            cancel.cancel();
        }
        run.await
    };
    let Some(Message::Assistant(answer)) = job.messages().last() else {
        return Err(io::Error::other("尚无完整答复，请核对原盘点单"));
    };
    if !matches!(&done, Ok(r) if r.exit == Exit::Complete && r.tools == 2)
        || device.snapshot() != [Stopped, Read(4)]
        || answer.text != "东库已停止，西库4件"
    {
        return Err(io::Error::other(format!("请核对原设备 {done:?}")));
    }
    let mut out = io::stdout().lock();
    writeln!(out, "{}", answer.text)?;
    out.flush()
}
