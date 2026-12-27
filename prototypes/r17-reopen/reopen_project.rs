//! 模拟受信宿主。仅用于隔离的合成目录，无历史根，标准输入来自私有登记记录。
use loushang::hosting::WorkspaceRoots;
use std::io::{self, Read, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    let [mode, project, state] = args.as_slice() else {
        return Err("用法 register|reopen 项目路径 私有目录".into());
    };
    if mode == "register" {
        let roots = WorkspaceRoots::open(project, state, &[])?;
        let stamp = roots.registration_stamp()?;
        roots.try_release().map_err(|(reason, _)| reason)?;
        io::stdout().write_all(stamp.as_bytes())?;
    } else if mode == "reopen" {
        let mut stamp = String::new();
        io::stdin().take(128).read_to_string(&mut stamp)?;
        let roots = WorkspaceRoots::reopen(project, state, &[], &stamp)?;
        roots.try_release().map_err(|(reason, _)| reason)?;
        writeln!(io::stdout(), "登记身份相符，已释放。文件访问需重新授权。")?;
    } else {
        return Err("请选择 register 或 reopen".into());
    }
    Ok(())
}
