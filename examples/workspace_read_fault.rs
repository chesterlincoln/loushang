//! 已明确许可读取一份配置。失败时给操作者下一步，不输出正文或主机路径。
use loushang::hosting::{Command, Error, Grant, Workspace};
use std::{fs, time::Duration};

fn inspect(w: &Workspace) -> Result<&'static str, Error> {
    match w.read("config") {
        Ok(text) if text.contains("price=") => Ok("已找到配置项"),
        Ok(_) => Ok("请核对配置项名称"),
        Err(Error::Denied) => Ok("请核对许可和文件类型，确认是无 NUL 的 UTF-8 文本"),
        Err(Error::Io) => Ok("读取故障，先检查运行环境，恢复后再重新取样"),
        Err(Error::Conflict) => Ok("位置或输入变化，重新确认项目和版本"),
        Err(other) => Err(other),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let project = tempfile::tempdir()?;
    let path = project.path().join("config");
    fs::write(&path, "price=7")?;
    let w = Workspace::open(
        project.path(),
        vec![Grant {
            path: "config".into(),
            writable: false,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )?;
    println!("{}", inspect(&w)?);
    // 模拟外部程序将配置换成非文本。工作区本身只有读权。
    fs::write(&path, [0xff])?;
    println!("{}", inspect(&w)?);
    Ok(())
}
