//! 私有演练目录。仅模拟两项批准，所有保存者均参与同一锁协议。
use loushang::hosting::{Cancellation, Effect, Error, Grant, Operation, Workspace};
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
};

fn project() -> io::Result<tempfile::TempDir> {
    let folder = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let root = folder.path();
    fs::write(root.join("stock"), "10")?;
    fs::write(root.join("unit"), "本")?;
    Ok(folder)
}

fn inputs() -> io::Result<Vec<Grant>> {
    let mut grants = vec![Grant {
        path: "stock".into(),
        writable: true,
    }];
    let mut args = std::env::args_os().skip(1);
    if let Some(flag) = args.next() {
        if flag != "unit" || args.next().is_some() {
            return Err(io::Error::other("可选参数为 unit"));
        }
        grants.push(Grant {
            path: "unit".into(),
            writable: false,
        });
    }
    Ok(grants)
}

async fn save(root: &std::path::Path, grants: Vec<Grant>) -> io::Result<String> {
    let open = || Workspace::open_files(root, grants.clone());
    let edit = |value: &str| Operation::Write {
        path: "stock".into(),
        text: value.into(),
    };
    let mut one = open().map_err(io::Error::other)?;
    let mut two = open().map_err(io::Error::other)?;
    let first = one.plan(edit("12")).map_err(io::Error::other)?;
    let second = two.plan(edit("10 本")).map_err(io::Error::other)?;
    let token = Cancellation::new();
    if !matches!(one.execute(first, &token).await, Ok(Effect::Written { .. })) {
        return Err(io::Error::other("演练保存未确认，临时目录将清理"));
    }
    match two.execute(second, &token).await {
        Err(Error::Conflict) => two.read("stock").map_err(io::Error::other),
        _ => Err(io::Error::other("未能确认冲突，临时目录将清理")),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let grants = inputs()?;
    let folder = project()?;
    let quantity = save(folder.path(), grants).await?;
    let mut out = io::stdout().lock();
    writeln!(out, "保存时发现冲突，原提案失效")?;
    writeln!(out, "当前数量 {quantity}")?;
    writeln!(out, "请重新核对并申请批准")?;
    out.flush()
}
