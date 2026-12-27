// Only synthetic data goes to stdout. A real host must authorize the
// recipient and bind the original, proposed bytes and version together.
use loushang::hosting::{Cancellation, Grant, Workspace, edit::Replacement};
use std::{
    error::Error,
    fs,
    io::{self, Write},
};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("stock.txt");
    fs::write(&path, "10 books\n")?;
    let grant = Grant {
        path: "stock.txt".into(),
        writable: false,
    };
    let w = Workspace::open_files(dir.path(), vec![grant])?;
    let draft = compare(&w, &path)?;
    write_comparison(&draft)
}

fn compare(w: &Workspace, path: &std::path::Path) -> Result<String, Box<dyn Error>> {
    let cancel = Cancellation::new();
    let base = w.copy_source("stock.txt", &cancel)?;
    let fixes = [Replacement {
        byte: 0,
        expected: "10",
        text: "12",
    }];
    let draft = w.prepare_copy(&base, &fixes, &cancel)?;
    // Simulate another editor. Offer only the historical proposal for comparison.
    fs::write(path, "15 books\n")?;
    if w.fingerprint()? == base.fingerprint() || w.read(base.path())? != "15 books\n" {
        return Err("未确认外部改动，停止导出".into());
    }
    Ok(draft)
}

fn write_comparison(draft: &str) -> Result<(), Box<dyn Error>> {
    let mut notice = io::stderr().lock();
    writeln!(notice, "原件已变，未写回项目。")?;
    writeln!(notice, "仅供对照，请重新核对。")?;
    notice.flush()?;
    let mut output = io::stdout().lock();
    if let Err(error) = output
        .write_all(draft.as_bytes())
        .and_then(|_| output.flush())
    {
        writeln!(notice, "副本输出未确认。请核查残件，勿自动重送。")?;
        return Err(error.into());
    }
    Ok(())
}
