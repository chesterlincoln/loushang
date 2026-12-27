//! 私有临时会话。归档端在清理完成前后分别提供一次只读记录。
use loushang::harness::execution_audit::{
    Fact::*, Observation, Order, SessionRecord, Status, Trail, inspect,
};
use loushang::harness::{Action, Binding, Disposition, Session, SessionDirectory, SessionSnapshot};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let work = tempfile::tempdir()?;
    fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700))?;
    let (view, original) = approved_invoice(work.path())?;
    // 合成执行方保留同一原单。实际使用须从独立可信存储读取并核对。
    let retained = original.clone();
    let facts = [
        Reserved,
        Dispatched,
        Started,
        Finished(Disposition::Succeeded),
        Cleaned,
    ];
    for n in [4, 5] {
        let trail = Trail {
            order: &retained,
            facts: &facts[..n],
        };
        let seen = inspect(&view, &original, Some(trail))?;
        let text = describe(seen);
        writeln!(io::stdout().lock(), "{text}")?;
    }
    Ok(())
}

fn describe(seen: Observation) -> &'static str {
    match (seen.session, seen.executor) {
        (_, Status::AwaitingCleanup(Disposition::NotStarted)) => "确认未启动，清理待核实。",
        (_, Status::AwaitingCleanup(_)) => "执行已结束，清理待核实。",
        (SessionRecord::Approved, Status::ConfirmedCleanup(Disposition::Succeeded)) => {
            "归档方已确认成功和清理，会话尚未登记结果。"
        }
        _ => "无法确认，请联系原执行方。",
    }
}

fn approved_invoice(
    root: &std::path::Path,
) -> Result<(SessionSnapshot, Order), Box<dyn std::error::Error>> {
    let call = "archive_7";
    let binding = Binding {
        session: "june".into(),
        product: "inbox".into(),
        workspace: "demo".into(),
        model: "offline".into(),
    };
    let mut session = SessionDirectory::scan(root)?.create(binding.clone())?;
    propose_and_approve(&mut session, call)?;
    let view = Session::inspect(root, &binding)?.ok_or("未取得会话记录")?;
    let original = Order {
        source: "device-a".into(),
        generation: 1,
        executor: "vault".into(),
        id: "june-7".into(),
        plan: "edition-a".into(),
        call: call.into(),
        approval: view.history_checkpoint(4)?,
    };
    Ok((view, original))
}

fn propose_and_approve(session: &mut Session, call: &str) -> Result<(), loushang::harness::Error> {
    for (id, entry) in [
        (
            "ask",
            Action::Begin {
                prompt: "归档发票".into(),
            },
        ),
        (
            "suggest",
            Action::Assistant {
                text: String::new(),
                calls: vec![call.to_string()],
            },
        ),
        (
            "plan",
            Action::Propose {
                call: call.to_string(),
                summary: "归档第七份发票".into(),
                version: "a".into(),
                expires: 100,
            },
        ),
        (
            "yes",
            Action::Decide {
                proposal: 3,
                approve: true,
                version: "a".into(),
                now: 80,
            },
        ),
    ] {
        session.apply(id, entry)?;
    }
    Ok(())
}
