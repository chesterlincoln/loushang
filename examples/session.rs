//! Simulate a lost result in a non-Coding product.
use loushang::harness::{Action::*, Binding, Error, Session};

fn main() -> std::result::Result<(), Error> {
    let mut session = Session::memory(Binding {
        session: "demo".into(),
        product: "notes".into(),
        workspace: "personal".into(),
        model: "offline".into(),
    });
    session.apply(
        "start",
        Begin {
            prompt: "保存草稿".into(),
        },
    )?;
    session.apply(
        "reply",
        Assistant {
            text: "准备保存".into(),
            calls: vec!["save".into()],
        },
    )?;
    let proposal = session.apply(
        "ask",
        Propose {
            call: "save".into(),
            summary: "保存到草稿箱".into(),
            version: "v1".into(),
            expires: 100,
        },
    )?;
    let approval = Decide {
        proposal: proposal.sequence,
        approve: true,
        version: "v1".into(),
        now: 80,
    };
    let intent = session.apply("approve", approval.clone())?;
    println!("新执行许可 {}", intent.permits_execution());
    session.recover()?;
    let replay = session.apply("approve", approval.clone())?;
    println!(
        "恢复后 {:?}，重放许可 {}",
        session.state(),
        replay.permits_execution()
    );
    session.recover()?;
    let second = session.apply("approve", approval)?;
    assert!(!second.permits_execution());
    println!("再次恢复后仍需人工核实 {:?}", session.state());
    session.apply(
        "check",
        Resolve {
            note: "人工检查确认草稿存在".into(),
        },
    )?;
    for entry in session.since(intent.sequence)? {
        println!("{} {:?}", entry.sequence, entry.action);
    }
    Ok(())
}
