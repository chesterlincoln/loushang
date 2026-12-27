//! 私有临时会话。归档端在清理完成前后分别提供一次只读记录。
use loushang::harness::{Action, Binding, Disposition, Session, SessionDirectory};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
};
use tool_consumer::{Fact::*, Order, Status, Trail, inspect};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let work = tempfile::tempdir()?;
    fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700))?;
    let binding = Binding {
        session: "june".into(),
        product: "inbox".into(),
        workspace: "demo".into(),
        model: "offline".into(),
    };
    let mut session = SessionDirectory::scan(work.path())?.create(binding.clone())?;
    let call = "archive_7".to_string();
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
                calls: vec![call.clone()],
            },
        ),
        (
            "plan",
            Action::Propose {
                call: call.clone(),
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
    let view = Session::inspect(work.path(), &binding)?.ok_or("未取得会话记录")?;
    let original = Order {
        source: "device-a".into(),
        generation: 1,
        executor: "vault".into(),
        id: "june-7".into(),
        plan: "edition-a".into(),
        call,
        approval: view.history_checkpoint(4)?,
    };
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
        let text = match (seen.session, seen.executor) {
            (_, Status::AwaitingCleanup(Disposition::NotStarted)) => "确认未启动，清理待核实。",
            (_, Status::AwaitingCleanup(_)) => "执行已结束，清理待核实。",
            (
                tool_consumer::SessionRecord::Approved,
                Status::ConfirmedCleanup(Disposition::Succeeded),
            ) => "归档方已确认成功和清理，会话尚未登记结果。",
            _ => "无法确认，请联系原执行方。",
        };
        writeln!(io::stdout().lock(), "{text}")?;
    }
    Ok(())
}
