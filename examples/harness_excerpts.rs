//! A single trusted reader can opt in to the last four eligible pairs.
//! Only use this option after verifying the source, recipient and permission.
use loushang::{
    agent::Exit,
    ai::{self, Message},
    harness::{
        Action, Binding, Session,
        governance::{Run, Start, Turn},
    },
};
#[path = "excerpts/desk.rs"]
mod desk;
use desk::{Desk, Offline};
use std::{io::Write, os::unix::fs::PermissionsExt, time::Duration};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))?
        .resolve("lab/writer")?
        .clone();
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let mut session = Session::open(
        root.path(),
        Binding {
            session: "reader".into(),
            product: "notes".into(),
            workspace: "library".into(),
            model: model.id().to_string(),
        },
    )?;
    session.apply(
        "ask",
        Action::Begin {
            prompt: "上次的编号？".into(),
        },
    )?;
    session.apply(
        "reply",
        Action::Assistant {
            text: "17".into(),
            calls: vec![],
        },
    )?;
    session.apply(
        "close",
        Action::Finish {
            success: true,
            reason: "done".into(),
        },
    )?;

    let desk = Offline::default();
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(desk.clone());
    turn.include_history = true;
    let mut run = Run {
        session: &mut session,
        product: &mut Desk,
        ui: &mut Desk,
        approval_timeout: Duration::from_secs(30),
    };
    let Start::Finished(report) = run
        .start("next", "下一号？", turn)
        .await
        .map_err(|_| "离线运行失败")?
    else {
        return Err("重复任务".into());
    };
    let expected = vec![
        Message::User("上次的编号？".into()),
        Message::AssistantText("17".into()),
        Message::User("下一号？".into()),
    ];
    if report.exit != Exit::Complete {
        return Err("模型未完成答复".into());
    }
    if desk.requests()? != [expected] {
        return Err("历史不一致".into());
    }
    writeln!(
        std::io::stdout().lock(),
        "离线核对通过，一组已确认问答和一个新问题。"
    )?;
    Ok(())
}
