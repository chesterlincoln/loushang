use desk::roles::{Desk, Next, Request, Reviewer};
use loushang::{
    agent::{Exit, Limits},
    ai::Cancellation,
};
use std::io::{self, Write};

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let mut desk = Desk::new(Limits { turns: 6, tools: 3 }, Reviewer::Normal);
    let cancel = Cancellation::new();
    for request in [
        Request::Draft {
            hour: 9,
            private: "内部排班，先拟周一9点".into(),
        },
        Request::Check(1),
        Request::Revise(1),
    ] {
        let report = desk
            .submit(request, cancel.clone())
            .await
            .map_err(|reason| io::Error::other(format!("交接被拒：{reason:?}")))?;
        if report.exit != Exit::Complete || desk.next_step() == Next::Blocked {
            return Err(io::Error::other("角色未完成，保留现场"));
        }
    }
    let revised = desk.saved().ok_or_else(|| io::Error::other("缺少修订稿"))?;
    writeln!(
        io::stdout().lock(),
        "第1版经只读检查退回，第{}版周一{}点开馆，待复核",
        revised.version,
        revised.hour
    )
}
