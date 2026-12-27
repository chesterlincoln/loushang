use loushang::harness::{
    Binding, SessionDirectory,
    inputs::Checkpoint,
    retention::{Block, Hold, Removal},
};
use std::{
    fs::{File, Permissions},
    io::{self, Write},
    os::unix::fs::{MetadataExt, PermissionsExt},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let root = tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()?;
    let original = File::open(root.path())?;
    let queue = prepare(root.path())?;
    let plan = submit(root.path(), &original, &queue)?;
    finish(root.path(), &original, &plan)
}

fn prepare(path: &std::path::Path) -> Result<Checkpoint> {
    let mut writer = SessionDirectory::scan(path)?.create(Binding {
        session: "invoice".into(),
        product: "billing".into(),
        workspace: "desk".into(),
        model: "local".into(),
    })?;
    let queue = writer.create_inputs()?.checkpoint();
    writer.rename("op1", 0, "核对发票")?;
    Ok(queue)
}

fn submit(path: &std::path::Path, original: &File, queue: &Checkpoint) -> Result<Removal> {
    let source = SessionDirectory::scan(path)?;
    let selected = source.summary("invoice")?;
    let plan = Removal::plan(&selected, "request-7", Some(queue))?;
    let review = |root: &File| {
        registered(original, root)?;
        Err(Hold::Evidence)
    };
    if plan.inspect(&source, Some(queue), review) != Err(Block::Held(Hold::Evidence)) {
        return Err("仍有未核实的保留义务".into());
    }
    writeln!(io::stdout().lock(), "关闭后可重开，签收证据仍在使用。")?;
    // 本例以一份固定合成请求模拟宿主解除保留、确认、保存原意图。
    let allowed = |root: &File| registered(original, root);
    plan.inspect(&source, Some(queue), allowed)?;
    plan.retire(&source, Some(queue), allowed)?;
    Ok(plan)
}

fn finish(path: &std::path::Path, original: &File, plan: &Removal) -> Result<()> {
    let allowed = |root: &File| registered(original, root);
    // 丢失回执。只尝试核对原单的收尾，不重新提交退役。
    let reopened = SessionDirectory::scan_checked(path, |f| allowed(f).is_ok())?;
    let result = plan.finish(&reopened, allowed)?;
    if result.remaining_inputs {
        return Err("仍须核对队列".into());
    }
    writeln!(io::stdout().lock(), "已核实原操作，日志与队列已清理。")?;
    Ok(())
}

fn registered(saved: &File, current: &File) -> std::result::Result<(), Hold> {
    let a = saved.metadata().map_err(|_| Hold::Unknown)?;
    let b = current.metadata().map_err(|_| Hold::Unknown)?;
    if (a.dev(), a.ino()) != (b.dev(), b.ino()) {
        return Err(Hold::Denied);
    }
    Ok(())
}
