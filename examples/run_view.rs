//! 两个独立进程在同一个私有示例目录重读记录。仅使用合成资料。
use loushang::harness::run_view::{Ending, Origin, Watch};
use loushang::harness::{Action, Binding, Error, HistoryCheckpoint, Session, SessionDirectory};
use std::{
    env, fs,
    io::{self, Write},
    path::Path,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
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
        Some("save") => save(home, &binding),
        Some("read") => read(home, &binding),
        _ => Err("请在私有空目录依次运行 save 和 read".into()),
    }
}

fn read(home: &Path, binding: &Binding) -> Result<()> {
    let screen = Watch::history(original()?);
    let frame = screen.capture(None, || {
        Session::inspect(home, binding)?.ok_or(Error::Stale)
    })?;
    show(frame)
}

fn show(frame: loushang::harness::run_view::Frame) -> Result<()> {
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
    Ok(())
}

fn original() -> Result<Origin> {
    // 独立保管与权限由私有夹具模拟。真实宿主须另验原登记、输入及最新位置。
    let file = fs::File::open("desk-start.json")?;
    if file.metadata()?.len() > 1024 {
        return Err("起点记录超限".into());
    }
    let begin: HistoryCheckpoint = serde_json::from_reader(file)?;
    Ok(Origin {
        source: "bulletin".into(),
        generation: 2,
        run: "today".into(),
        begin,
    })
}

fn save(home: &Path, binding: &Binding) -> Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(home)?;
    let mut writer = SessionDirectory::scan(home)?.create(binding.clone())?;
    writer.apply(
        "ask",
        Action::Begin {
            prompt: "摘要".into(),
        },
    )?;
    remember_begin(home, binding)?;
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
    Ok(())
}

fn remember_begin(home: &Path, binding: &Binding) -> Result<()> {
    let snapshot = Session::inspect(home, binding)?.ok_or(Error::Stale)?;
    let mut file = fs::File::create_new("desk-start.json")?;
    serde_json::to_writer(&mut file, &snapshot.history_checkpoint(1)?)?;
    file.sync_all()?;
    Ok(())
}
