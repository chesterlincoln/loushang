//! 授权和目录映射由宿主管理。示例把意图、可信 Pin 和独立来件随程序保留，重启后仍可核对。
use loushang::harness::plugins::{
    author::Pin,
    local::{Action, Error, Store},
};
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
};

fn management_error(error: Error) -> Box<dyn std::error::Error> {
    match error {
        Error::Uncertain => "停止写入，用原目录 --check 重查".into(),
        other => other.into(),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("需要私有目录的绝对路径")?);
    let check_only = match args.next() {
        None => false,
        Some(flag) if flag == "--check" && args.next().is_none() => true,
        _ => return Err("只读重查请在路径后加 --check".into()),
    };
    let (product, workspace) = ("desk", "reader");
    let (operation, action, before, source) = ("deliver-7", Action::Install, 0, "press");
    let expected = Pin {
        id: "review".into(),
        release: 2,
        sha256: "635c7e2ef730f00b5be2a08379d2f55849201b08ae150b5e600bb30db8762d0f".into(),
    };
    let original = include_bytes!("../data/resources/review.bundle");
    if !check_only {
        let mut store = match Store::create(&root, product, workspace) {
            Err(Error::Conflict) => return Err("目录非空，请用 --check 重查".into()),
            result => result.map_err(management_error)?,
        };
        store
            .apply(operation, action, before, source, &expected, original)
            .map_err(management_error)?;
    }

    // 此处不依赖 apply 的响应。只读重查不得重新提交或拿当前源文件来代替来件。
    let store = Store::open(&root, product, workspace).map_err(management_error)?;
    let saved = match store.confirm(operation, action, before, source, &expected, original) {
        Ok(Some(receipt)) => receipt,
        Ok(None) => return Err("无终局，停止并核实原请求".into()),
        Err(Error::Conflict) => return Err("同号异参，不能认领旧回执".into()),
        Err(error) => return Err(error.into()),
    };
    let revision = saved.outcome.map_err(|e| format!("安装被拒 {e:?}"))?;
    let package = store.read(operation)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{operation} 安装已提交，清单 {revision}")?;
    writeln!(
        out,
        "{} v{} 已复核",
        package.pin().id,
        package.pin().release
    )?;
    writeln!(out, "未加载，未授权")?;
    out.flush()?;
    Ok(())
}
