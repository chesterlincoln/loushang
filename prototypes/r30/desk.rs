//! 两个独立进程在同一个私有示例目录重读记录。仅使用合成资料。
use loushang::harness::{Action, Binding, Error, HistoryCheckpoint, Session, SessionDirectory};
use std::{
    env, fs,
    io::{self, Write},
};
use tool_consumer::{Ending, Origin, Watch};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = &env::current_dir()?.join("desk-data");
    let binding = Binding {
        session: "desk".into(),
        product: "notes".into(),
        workspace: "town".into(),
        model: "local".into(),
    };
    match env::args_os()
        .nth(1)
        .and_then(|arg| arg.into_string().ok())
        .as_deref()
    {
        Some("save") => {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().mode(0o700).create(home)?;
            let mut writer = SessionDirectory::scan(home)?.create(binding.clone())?;
            writer.apply(
                "ask",
                Action::Begin {
                    prompt: "摘要".into(),
                },
            )?;
            let snapshot = Session::inspect(home, &binding)?.ok_or(Error::Stale)?;
            let mut file = fs::File::create_new("desk-start.json")?;
            serde_json::to_writer(&mut file, &snapshot.history_checkpoint(1)?)?;
            file.sync_all()?;
            writer.apply(
                "reply",
                Action::Assistant {
                    text: "本周无变更".into(),
                    calls: vec![],
                },
            )?;
            writer.apply(
                "done",
                Action::Finish {
                    success: true,
                    reason: "complete".into(),
                },
            )?;
        }
        Some("read") => {
            // 独立保管与权限由私有夹具模拟。真实宿主须另验原登记、输入及最新位置。
            let file = fs::File::open("desk-start.json")?;
            if file.metadata()?.len() > 1024 {
                return Err("起点记录超限".into());
            }
            let begin: HistoryCheckpoint = serde_json::from_reader(file)?;
            let screen = Watch::history(Origin {
                source: "bulletin".into(),
                generation: 2,
                run: "today".into(),
                begin,
            });
            let frame = screen.capture(None, || {
                Session::inspect(home, &binding)?.ok_or(Error::Stale)
            })?;
            let line = frame.latest_reply.ok_or("尚未保存回复")?;
            if !matches!(frame.ending, Some(Ending::Finished { success: true, .. }))
                || frame.driver.is_some()
            {
                return Err("未能核实原会话已正常收尾".into());
            }
            writeln!(
                io::stdout().lock(),
                "原会话已记录正常结束，回复在第{line}条。无实时预览。"
            )?;
        }
        _ => return Err("请在私有空目录依次运行 save 和 read".into()),
    }
    Ok(())
}
