//! 模拟受信宿主。仅用于隔离的合成目录，无历史根，标准输入来自私有登记记录。
use loushang::hosting::WorkspaceRoots;
use std::{
    ffi::OsStr,
    io::{self, Read, Write},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn register(project: &OsStr, state: &OsStr) -> Result<String> {
    let roots = WorkspaceRoots::open(project, state, &[])?;
    let stamp = roots.registration_stamp()?;
    roots.try_release().map_err(|(reason, _)| reason)?;
    Ok(stamp)
}

fn reopen(project: &OsStr, state: &OsStr) -> Result<WorkspaceRoots> {
    let mut stamp = String::new();
    io::stdin()
        .take(128)
        .read_to_string(&mut stamp)
        .map_err(|error| format!("读取登记失败 ({:?})", error.kind()))?;
    Ok(WorkspaceRoots::reopen(project, state, &[], &stamp)?)
}

fn main() -> Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [mode, project, state] = args.as_slice() else {
        return Err("用法 register|reopen 项目路径 私有目录".into());
    };
    let mut out = io::stdout().lock();
    if mode == "register" {
        out.write_all(register(project, state)?.as_bytes())?;
    } else if mode == "reopen" {
        let roots = reopen(project, state)
            .map_err(|reason| format!("{reason}，请核对原位置并保留旧记录"))?;
        roots.try_release().map_err(|(reason, _)| reason)?;
        writeln!(out, "登记身份相符，已释放。文件访问需重新授权。")?;
    } else {
        return Err("请选择 register 或 reopen".into());
    }
    out.flush()?;
    Ok(())
}
