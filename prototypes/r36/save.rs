//! 私有演练目录。所有保存者均参与同一锁协议。
use loushang::hosting::{Cancellation, Effect, Error, Grant, Operation, Workspace};
use std::{
    fs,
    io::{self, Write},
};
#[tokio::main(flavor = "current_thread")]
async fn main() -> io::Result<()> {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    fs::write(root.join("stock"), "10")?;
    fs::write(root.join("unit"), "本")?;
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
    let mut out = io::stdout().lock();
    if !matches!(one.execute(first, &token).await, Ok(Effect::Written { .. })) {
        return Err(io::Error::other("首次保存未确认，请核实现场"));
    }
    match two.execute(second, &token).await {
        Err(Error::Conflict) => {
            writeln!(out, "保存时发现冲突，原提案失效")?;
            writeln!(
                out,
                "当前数量 {}",
                two.read("stock").map_err(io::Error::other)?
            )?;
            writeln!(out, "请重新核对并申请批准")?;
            out.flush()
        }
        _ => Err(io::Error::other("未能确认冲突，停止操作")),
    }
}
