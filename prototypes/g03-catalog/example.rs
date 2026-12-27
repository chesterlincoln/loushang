//! 显式追加一份清单，错误时继续使用原快照，修正后重新提交。
use loushang::{
    ai::Catalog,
    apphost::catalog::{Rejection, extend},
    foundation::json::Limits,
};
use std::io::{self, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut active = Catalog::builtin()?;
    let limits = Limits::default();
    let mut out = io::stdout().lock();
    let lab = include_str!("../data/lab.json");
    let bad = lab.replacen('{', "{\n  \"version\": 2,", 1);
    match extend(&active, &bad, limits) {
        Err(e @ Rejection::Format { .. }) => {
            writeln!(out, "{e}，保留 {} 项", active.models().len())?
        }
        Err(e) => return Err(e.into()),
        Ok(_) => return Err("意外接受错误声明".into()),
    }
    active = extend(&active, lab, limits)?;
    writeln!(
        out,
        "已加入 {}，现有 {} 项",
        active.resolve("lab/writer")?.id(),
        active.models().len()
    )?;
    out.flush()?;
    Ok(())
}
