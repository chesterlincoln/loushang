//! 离线检查。每组依次为文本、流、工具、工具流、结构化。
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report = readiness::report()?;
    let mut hint = io::stderr().lock();
    writeln!(
        hint,
        "仅离线准备，未发送。按文本、流、工具、工具流、结构化排列。"
    )?;
    writeln!(hint, "+ 可准备，D 通用预检和 HTTP 均拒绝，H 仅 HTTP 拒绝。")?;
    let mut out = io::stdout().lock();
    out.write_all(report.as_bytes())?;
    out.flush()?;
    Ok(())
}
