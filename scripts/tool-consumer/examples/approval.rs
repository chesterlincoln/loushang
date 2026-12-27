//! 离线模拟只同意将特定批注归档到指定条目。真实用户须能完整阅读并主动决定。
#[path = "../archive.rs"]
mod archive;
use archive::{Archive, prepare};
use loushang::{
    ai::Cancellation,
    harness::{
        Action, Entry,
        governance::{
            Interaction, Run,
            approval::{Answer, Review, Right},
        },
    },
};
use std::{
    io::{self, Write},
    time::Duration,
};

struct Local;
#[async_trait::async_trait]
impl Interaction for Local {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        None
    }
    // 只允许此次预先授权的私有样本。
    fn permits_review(&self, _: Right) -> bool {
        true
    }
    async fn review(&mut self, item: Review<'_>) -> Option<Answer> {
        let Action::Propose {
            summary, expires, ..
        } = &item.entry.action
        else {
            return None;
        };
        let mut out = io::stdout().lock();
        let Some(details) = item.details() else {
            writeln!(
                out,
                "{summary}，提案 {}，截止 Unix 秒上界 {expires}",
                item.entry.sequence
            )
            .ok()?;
            return Some(item.open());
        };
        let plan = details.impact;
        writeln!(
            out,
            "{} {}，{}，{}，{}，{}，{}",
            details.tool,
            details.arguments,
            plan.action,
            plan.target,
            plan.parameters,
            plan.permissions,
            plan.consequences
        )
        .ok()?;
        out.flush().ok()?;
        if plan.target == "收件箱/42" && *details.arguments == serde_json::json!({"note":"已校对"})
        {
            Some(details.approve())
        } else {
            Some(item.refuse())
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut archive = Archive::new("收件箱/42");
    let (dir, mut session, call) = prepare(&archive, "已校对")?;
    let reply = Run {
        session: &mut session,
        product: &mut archive,
        ui: &mut Local,
        approval_timeout: Duration::from_secs(180),
    }
    .handle(&call, &Cancellation::new())
    .await
    .map_err(|_| "本次离线演示已中止，临时会话退出后不可查询")?;
    if reply.failed || archive.saved != [("收件箱/42".to_owned(), call)] {
        return Err("未确认归档".into());
    }
    session.apply(
        "end",
        Action::Finish {
            success: true,
            reason: "已核实".into(),
        },
    )?;
    drop(session);
    dir.close()?;
    Ok(writeln!(io::stdout().lock(), "已核实本地归档 1 项")?)
}
