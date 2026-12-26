//! Two local approvals on a disposable file. A real service must also
//! record approvals and attribute commits by their receipts, not a later read.
use loushang::hosting::*;
use std::{fs, time::Duration};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("note");
    fs::write(&path, "initial\n")?;
    let open = || {
        Workspace::open(
            dir.path(),
            vec![Grant {
                path: "note".into(),
                writable: true,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(1),
            },
        )
    };
    let mut first = open()?;
    let mut second = open()?;
    assert_eq!(first.identity(), second.identity());
    let propose = |w: &Workspace, value: &str| {
        w.plan(Operation::Write {
            path: "note".into(),
            text: value.into(),
        })
    };
    let left = propose(&first, "first edit\n")?;
    let right = propose(&second, "other edit\n")?;
    assert_eq!(left.fingerprint(), right.fingerprint());
    println!("{}\n{}", left.preview(), right.preview());
    // In a service, obtain each approval and record each intent before executing.
    let token = Cancellation::new();
    let (a, b) = tokio::join!(first.execute(left, &token), second.execute(right, &token));
    let (writer, after, reviewer) = match (a, b) {
        (Ok(Effect::Written { after, .. }), Err(Error::Conflict)) => ("第一个", after, &second),
        (Err(Error::Conflict), Ok(Effect::Written { after, .. })) => ("第二个", after, &first),
        (Err(Error::Conflict), Err(Error::Conflict)) => {
            println!("两项均冲突，请重新读取和审批。本次没有提交。");
            return Ok(());
        }
        (Err(Error::Unknown), _) | (_, Err(Error::Unknown)) => {
            return Err("按原意图核查结果，禁止自动重试".into());
        }
        results => return Err(format!("unexpected outcomes {results:?}").into()),
    };
    println!("{writer}工作区提交成功，写入摘要为 {after}。另一项冲突。");
    // Recheck the selected root and read authorization in a real service.
    let base = reviewer.fingerprint()?;
    let current = reviewer.read("note")?;
    println!("当前内容为 {current}");
    let revised = propose(reviewer, &format!("{current}additional edit\n"))?;
    if revised.fingerprint() != base {
        return Err("输入已更新，须重新核对".into());
    }
    println!("{}\n等待新的批准，尚未执行。", revised.preview());
    Ok(())
}
