//! 同批两项工作，过期后明确拒绝第一项，再读取第二项。全程本地模拟。
use loushang::harness::{Action::*, Binding, Error, SessionDirectory, State};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let mut session = SessionDirectory::scan(root.path())?.create(Binding {
        product: "notes".into(),
        workspace: "desk".into(),
        session: "plan".into(),
        model: "offline".into(),
    })?;
    session.apply(
        "ask",
        Begin {
            prompt: "校对两条笔记".into(),
        },
    )?;
    session.apply(
        "batch",
        Assistant {
            text: String::new(),
            calls: vec!["edit".into(), "read".into()],
        },
    )?;
    let proposal = session.apply(
        "change",
        Propose {
            call: "edit".into(),
            summary: "替换第一条笔记".into(),
            version: "v2".into(),
            expires: 20,
        },
    )?;
    let choose = |approve, now, version: &str| Decide {
        proposal: proposal.sequence,
        approve,
        now,
        version: version.into(),
    };
    if session.apply("reply", choose(true, 20, "v1")) != Err(Error::Expired)
        || session.apply("reply", choose(true, 16, "v1")) != Err(Error::Stale)
        || session.apply("reply", choose(true, 16, "v2")) != Err(Error::Expired)
        || !session.since(proposal.sequence)?.is_empty()
    {
        return Err("过期提案状态异常，停止处理".into());
    }
    let refuse = choose(false, 24, "v2");
    let receipt = session.apply("skip", refuse.clone())?;
    if receipt.permits_execution() || !receipt.fresh {
        return Err("拒绝未确认".into());
    }
    session.apply(
        "read",
        Observe {
            call: "read".into(),
            content: "第二条笔记无需修改".into(),
            failed: false,
        },
    )?;
    session.apply(
        "end",
        Finish {
            success: true,
            reason: "首项跳过，第二项已核对".into(),
        },
    )?;
    let seen = session.apply("skip", refuse)?;
    if seen.sequence != receipt.sequence
        || seen.fresh
        || seen.permits_execution()
        || session.state() != &State::Idle
    {
        return Err("回执不符，请核实原会话".into());
    }
    writeln!(
        std::io::stdout().lock(),
        "过期修改已拒绝，确认位置 {}。第二项已核对。",
        seen.sequence
    )?;
    Ok(())
}
