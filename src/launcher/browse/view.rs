//! 仅处理当前终端的文本。输入不能转成路径。
use std::io::{self, BufRead, Read};

pub type Result<T> = std::result::Result<T, &'static str>;

pub fn show(text: &str) -> Result<()> {
    crate::output(io::stdout().lock(), format_args!("{text}\n"))
        .map_err(|_| "显示失败，请检查终端。")
}

pub fn answer() -> Result<String> {
    let mut line = String::new();
    io::stdin()
        .lock()
        .take(260)
        .read_line(&mut line)
        .map_err(|_| "无法读取输入，请使用 UTF-8 终端。")?;
    if line.is_empty() {
        return Ok("q".into());
    }
    if !line.ends_with('\n') {
        return Err("输入未结束或过长，请重新打开。");
    }
    line.pop();
    Ok(line)
}

pub fn confirm(project: &str, tree: &str, ext: &[String]) -> Result<bool> {
    show(&format!(
        "Loushang · 本地只读\n项目  {project:?}\n目录  {tree:?}\n后缀  {ext:?}\n\
         列目录，可读匹配文件并在此显示。\n\
         含忽略、未跟踪及新增文件。\n可能包含敏感信息。\n\
         不联网，不写入，不运行命令。\n\
         输入 y 允许，其他输入退出。"
    ))?;
    Ok(answer()? == "y")
}

pub fn preview(path: &str, start: usize, text: &str, total: usize) -> Result<()> {
    show(&format!("文件  {} · 共 {total} 行", path.escape_debug()))?;
    if total == 0 {
        return show("空文件。");
    }
    for (offset, line) in text.split_terminator('\n').enumerate() {
        let mut chars = line.chars();
        let part: String = chars.by_ref().take(160).collect();
        let marker = if chars.next().is_some() {
            " …（截断，请在本地编辑器查看）"
        } else {
            ""
        };
        show(&format!("{} │ {part:?}{marker}", start + offset))?;
    }
    if total.saturating_sub(start) >= super::ROWS {
        show("仍有后续，按 + 查看。")?;
    }
    Ok(())
}

pub fn prompt() -> Result<String> {
    show(
        "编号 查看 · /片段 搜索\n+ 后六行 · - 前六行\nl 列文件 · n 下页 · p 上页\nr 重开 · q 退出",
    )?;
    answer()
}
