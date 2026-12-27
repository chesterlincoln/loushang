//! 从标准输入读取已获准检查的单个包。只接受独立保管的 review 第 2 版原件。
use loushang::harness::plugins::author::{Pin, verify};
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> ExitCode {
    match inspect() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "未能完成核对或输出（{error}）。");
            ExitCode::FAILURE
        }
    }
}

fn inspect() -> Result<(), Box<dyn std::error::Error>> {
    // 示例将已核对的预期编入维护者程序。切勿用本次来件重建预期。
    let expected = Pin {
        id: "review".into(),
        release: 2,
        sha256: "635c7e2ef730f00b5be2a08379d2f55849201b08ae150b5e600bb30db8762d0f".into(),
    };
    let mut input = Vec::new();
    io::stdin().lock().take(65_537).read_to_end(&mut input)?;
    let package = verify(&input, Some(&expected))?;
    let mut out = io::stdout().lock();
    writeln!(out, "review v2 与预期原件相符。")?;
    writeln!(
        out,
        "能力 {} 项，资源 {} 项。",
        package.manifest().capabilities.len(),
        package.manifest().resources.len()
    )?;
    writeln!(out, "未装载，未授权。")?;
    out.flush()?;
    Ok(())
}
