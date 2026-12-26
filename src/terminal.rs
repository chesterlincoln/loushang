use crate::launcher::{Info, Result};
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::*,
};
use loushang::{
    apphost::{Client, Phase, View},
    clients::{Intent, hint, parse, safe},
    harness::work::Stage,
};
use std::{
    io::{self, BufRead, Write},
    time::Duration,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};
use uuid::Uuid;

fn submit(client: &Client, line: &str) -> std::result::Result<bool, String> {
    let result = match parse(line)? {
        Intent::Quit => return Ok(true),
        Intent::Cancel => client.cancel(),
        Intent::Resolve(s) => client.resolve(&s),
        Intent::Decide(id, yes) => client.approve(id, yes).map(|_| ()),
        Intent::Send(prompt) => client
            .send(&Uuid::new_v4().to_string(), &prompt)
            .map(|_| ()),
    };
    result
        .map(|_| false)
        .map_err(|e| format!("操作未受理 · {e}，请查看当前状态和序号"))
}
fn lines(v: &View, streamed: &str) -> String {
    let mut text = String::new();
    for (i, line) in v.lines.iter().enumerate() {
        let label = match line.kind.as_str() {
            "user" => "我",
            "assistant" => "助手",
            "read" => "读取",
            "denied" => "拒绝",
            "proposal" => "请核对",
            "decision" => "审批",
            "failed" => "未通过",
            "result" => "执行结果",
            "stop" => "停止",
            "title" => "会话标题",
            "note" => "用户备注",
            "settled" => "执行方确认",
            _ => "结束",
        };
        if i == 0
            && line.kind == "assistant"
            && !streamed.is_empty()
            && let Some(rest) = line.text.strip_prefix(streamed)
        {
            text.push_str(&format!("{}  [助手 #{}]\n", safe(rest), line.sequence));
            continue;
        }
        let mut body = line.text.clone();
        if matches!(line.kind.as_str(), "result" | "failed")
            && let Ok(value) = serde_json::from_str::<serde_json::Value>(&body)
        {
            if let Some(diff) = value["diff"].as_str() {
                body = format!("已写入\n{diff}")
            } else if let Some(output) = value["output"].as_str() {
                body = output.into()
            }
        }
        text.push_str(&format!("\n#{} {label}  {}\n", line.sequence, safe(&body)));
    }
    text
}
fn status(v: &View) -> String {
    let work = match v.work.stage {
        Stage::Verified => format!(
            "修复已验证 · 基线 #{} · 复测 #{}",
            v.work.baseline.unwrap_or(0),
            v.work.check.unwrap_or(0)
        ),
        Stage::Stale => "文件已变，验证已失效".into(),
        Stage::Changed => "已修改，尚未验证".into(),
        Stage::Open => String::new(),
    };
    format!("{}  {work}", safe(&v.status))
}
fn success(v: &View) -> bool {
    v.phase == Phase::Idle
        && !matches!(v.work.stage, Stage::Changed | Stage::Stale)
        && matches!(v.status.as_str(), "就绪" | "本轮已结束")
}
pub async fn cli(c: Client, info: &Info) -> Result<bool> {
    println!("{}", info.summary());
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(s) = line else { break };
            if tx.blocking_send(s).is_err() {
                break;
            }
        }
    });
    let mut tick = tokio::time::interval(Duration::from_millis(60));
    let (mut cursor, mut prev, mut draft) = (0, String::new(), String::new());
    loop {
        let v = c.view(cursor)?;
        let label = format!("{} · {}", status(&v), hint(&v));
        if !v.lines.is_empty() {
            print!("{}", lines(&v, &draft));
            cursor = v.cursor;
            draft.clear();
        }
        if label != prev {
            println!("\n{label}");
            prev = label
        }
        if !v.draft.is_empty() && draft != v.draft {
            print!("{}", safe(v.draft.strip_prefix(&draft).unwrap_or(&v.draft)));
            draft.clone_from(&v.draft);
        }
        io::stdout().flush()?;
        tokio::select! {
            _=tokio::signal::ctrl_c()=>return Ok(success(&v)),
            _=tick.tick()=>{},
            input=rx.recv()=>{
                let Some(input)=input else{return Ok(success(&v))};
                match submit(&c,&input){
                    Ok(true)=>return Ok(success(&v)),Ok(false)=>{},Err(e)=>{eprintln!("{e}");prev.clear()}
                }
            }
        }
    }
}

struct Screen;
impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(
            io::stdout(),
            event::DisableBracketedPaste,
            cursor::Show,
            LeaveAlternateScreen
        );
        let _ = disable_raw_mode();
    }
}
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut rows = vec![];
    for line in text.lines() {
        let mut row = String::new();
        let mut used = 0;
        for ch in line.chars() {
            let n = ch.width().unwrap_or(0);
            if used + n > width {
                rows.push(std::mem::take(&mut row));
                used = 0
            }
            if n <= width {
                row.push(ch);
                used += n;
            }
        }
        rows.push(row);
    }
    rows
}
fn clip(s: &str, n: usize) -> String {
    let mut k = 0;
    s.chars()
        .take_while(|ch| {
            k += ch.width().unwrap_or(0);
            k <= n
        })
        .collect()
}
pub async fn tui(c: Client, info: &Info) -> Result<bool> {
    enable_raw_mode()?;
    let _screen = Screen;
    let mut out = io::stdout();
    execute!(
        out,
        EnterAlternateScreen,
        event::EnableBracketedPaste,
        cursor::Hide
    )?;
    let mut history = info.summary();
    let mut input = String::new();
    let mut error = String::new();
    let mut scroll = 0usize;
    let mut cursor = 0;
    let mut render = true;
    let mut last = String::new();
    loop {
        let v = c.view(cursor)?;
        if v.cursor != cursor {
            history.push_str(&lines(&v, ""));
            cursor = v.cursor;
            render = true;
        }
        let (cols, rows) = size()?;
        let w = usize::from(cols.saturating_sub(1)).max(1);
        let page = usize::from(rows.saturating_sub(5)).max(1);
        let label = format!("{}  {}", status(&v), hint(&v));
        let key = format!("{label} {} {cols} {rows}", v.draft.len());
        if render || key != last {
            last = key;
            let mut visible = wrap(&history, w);
            visible.extend(wrap(&safe(&v.draft), w));
            scroll = scroll.min(visible.len().saturating_sub(page));
            let end = visible.len().saturating_sub(scroll);
            queue!(
                out,
                cursor::Hide,
                Clear(ClearType::All),
                cursor::MoveTo(0, 0),
                SetForegroundColor(Color::Cyan),
                Print(clip(
                    &format!("LOUSHANG   /   Coding     {}", safe(&info.session)),
                    w
                )),
                ResetColor
            )?;
            for (i, row) in visible[end.saturating_sub(page)..end].iter().enumerate() {
                queue!(out, cursor::MoveTo(0, i as u16 + 1), Print(row))?
            }
            let tip = if error.is_empty() {
                hint(&v)
            } else {
                error.clone()
            };
            let input_view = wrap(&safe(&input), w.saturating_sub(3).max(1))
                .pop()
                .unwrap_or_default();
            queue!(
                out,
                cursor::MoveTo(0, rows.saturating_sub(4)),
                SetForegroundColor(Color::Cyan),
                Print(clip(&status(&v), w)),
                cursor::MoveTo(0, rows.saturating_sub(3)),
                SetForegroundColor(Color::Yellow),
                Print(clip(&tip, w)),
                cursor::MoveTo(0, rows.saturating_sub(1)),
                SetForegroundColor(Color::DarkGrey),
                Print(clip(
                    "Enter 提交   Esc 取消   PgUp/PgDn 滚动   Ctrl+C 退出",
                    w
                )),
                ResetColor,
                cursor::MoveTo(0, rows.saturating_sub(2)),
                Print("> "),
                Print(&input_view),
                cursor::MoveTo((input_view.width() + 2) as u16, rows.saturating_sub(2)),
                cursor::Show
            )?;
            out.flush()?;
            render = false;
        }
        if !event::poll(Duration::from_millis(50))? {
            tokio::task::yield_now().await;
            continue;
        }
        render = true;
        match event::read()? {
            Event::Paste(paste) if input.len() + paste.len() <= 16384 => {
                input.push_str(&paste.replace(['\n', '\r'], " "))
            }
            Event::Key(k) if k.kind == KeyEventKind::Press => {
                error.clear();
                match k.code {
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                        return Ok(success(&v));
                    }
                    KeyCode::Char(ch)
                        if !ch.is_control() && input.len() + ch.len_utf8() <= 16384 =>
                    {
                        input.push(ch)
                    }
                    KeyCode::Backspace => {
                        input.pop();
                    }
                    KeyCode::Esc => {
                        input.clear();
                        c.cancel()?;
                    }
                    KeyCode::PageUp => scroll = scroll.saturating_add(page),
                    KeyCode::PageDown => scroll = scroll.saturating_sub(page),
                    KeyCode::Enter => match submit(&c, &input) {
                        Ok(true) => return Ok(success(&v)),
                        Ok(false) => {
                            input.clear();
                            scroll = 0
                        }
                        Err(e) => error = e,
                    },
                    _ => {}
                }
            }
            _ => {}
        }
    }
}
