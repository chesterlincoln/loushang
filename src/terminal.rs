mod shortcuts;

use crate::{
    combine,
    launcher::{Info, Result},
    output,
};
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
};
use std::{
    io::{self, BufRead, Read, Write},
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
fn label(kind: &str) -> &'static str {
    const LABELS: &[(&str, &str)] = &[
        ("user", "我"),
        ("assistant", "助手"),
        ("read", "读取"),
        ("denied", "拒绝"),
        ("proposal", "请核对"),
        ("decision", "审批"),
        ("failed", "未通过"),
        ("result", "执行结果"),
        ("stop", "停止"),
        ("title", "会话标题"),
        ("note", "用户备注"),
        ("settled", "执行方确认"),
        ("input_commit", "本地收录"),
        ("finish", "结束"),
    ];
    LABELS
        .iter()
        .find(|(name, _)| *name == kind)
        .map_or("记录", |(_, text)| text)
}

fn lines(v: &View, streamed: &str) -> String {
    let mut text = String::new();
    for (i, line) in v.lines.iter().enumerate() {
        if i == 0
            && line.kind == "assistant"
            && !streamed.is_empty()
            && let Some(rest) = line.text.strip_prefix(streamed)
        {
            text.push_str(&format!("{}  [助手 #{}]\n", safe(rest), line.sequence));
            continue;
        }
        text.push_str(&format!(
            "\n#{} {}  {}\n",
            line.sequence,
            label(&line.kind),
            crate::line_body(line)
        ));
    }
    text
}
fn status(v: &View) -> String {
    format!("{}  {}", safe(&v.status), crate::work_summary(&v.work))
}
const MAX_MESSAGE_BYTES: usize = 16384;
type Input = io::Result<Option<String>>;

fn read_input(reader: &mut impl BufRead) -> Input {
    // Make room for CRLF, but never buffer an entire unbounded line.
    let mut bytes = Vec::new();
    reader
        .take((MAX_MESSAGE_BYTES + 2) as u64)
        .read_until(b'\n', &mut bytes)?;
    if bytes.is_empty() {
        return Ok(None);
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
        if bytes.last() == Some(&b'\r') {
            bytes.pop();
        }
    }
    if bytes.len() > MAX_MESSAGE_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|_| io::ErrorKind::InvalidData.into())
}
fn forward_input(tx: tokio::sync::mpsc::Sender<Input>) {
    let mut reader = io::stdin().lock();
    loop {
        let item = read_input(&mut reader);
        let done = !matches!(item, Ok(Some(_)));
        if tx.blocking_send(item).is_err() || done {
            break;
        }
    }
}
fn received(item: Option<Input>) -> Result<Option<String>> {
    match item {
        Some(Ok(line)) => Ok(line),
        Some(Err(_)) | None => {
            Err("输入失败，请检查输入通道、UTF-8 与单行长度，核对原会话后再继续。".into())
        }
    }
}

#[derive(Default)]
struct Transcript {
    cursor: u64,
    prev: String,
    draft: String,
}

impl Transcript {
    fn display(&mut self, mut out: impl Write, v: &View) -> Result<()> {
        let label = format!("{} · {}", status(v), hint(v));
        if !v.lines.is_empty() {
            output(&mut out, format_args!("{}", lines(v, &self.draft)))?;
            self.cursor = v.cursor;
            self.draft.clear();
        }
        if label != self.prev {
            output(&mut out, format_args!("\n{label}\n"))?;
            self.prev = label
        }
        if !v.draft.is_empty() && self.draft != v.draft {
            output(
                &mut out,
                format_args!(
                    "{}",
                    safe(v.draft.strip_prefix(&self.draft).unwrap_or(&v.draft))
                ),
            )?;
            self.draft.clone_from(&v.draft);
        }
        Ok(())
    }
}

pub async fn cli(c: &Client, info: &Info) -> Result<u64> {
    let mut signal = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    c.view(0)?;
    let mut out = io::stdout();
    output(&mut out, format_args!("{}\n", info.summary()))?;
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    std::thread::Builder::new().spawn(move || forward_input(tx))?;
    let mut tick = tokio::time::interval(Duration::from_millis(60));
    let mut text = Transcript::default();
    loop {
        text.display(&mut out, &c.view(text.cursor)?)?;
        tokio::select! {
            event = signal.recv() => {
                event.ok_or("无法监听中断，请核对原会话。")?;
                return Ok(text.cursor);
            }
            _ = tick.tick() => {}
            input = rx.recv() => {
                let Some(line) = received(input)? else { return Ok(text.cursor) };
                match submit(c, &line) {
                    Ok(true) => return Ok(text.cursor),
                    Ok(false) => {}
                    Err(e) => {
                        c.view(text.cursor)?;
                        output(io::stderr(), format_args!("{e}\n"))?;
                        text.prev.clear();
                    }
                }
            }
        }
    }
}

struct Screen(bool);
impl Screen {
    fn open() -> Result<Self> {
        enable_raw_mode()?;
        let mut screen = Self(true);
        if let Err(error) = execute!(
            io::stdout(),
            EnterAlternateScreen,
            event::EnableBracketedPaste,
            cursor::Hide
        ) {
            return combine(Err(error.into()), screen.close());
        }
        Ok(screen)
    }

    fn close(&mut self) -> Result<()> {
        self.0 = false;
        let restored = execute!(
            io::stdout(),
            event::DisableBracketedPaste,
            cursor::Show,
            LeaveAlternateScreen
        );
        let raw = disable_raw_mode();
        restored?;
        raw?;
        Ok(())
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        if self.0 {
            let _ = self.close();
        }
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
pub async fn tui(c: &Client, info: &Info) -> Result<u64> {
    let mut screen = Screen::open()?;
    let interaction = screen_loop(c, info).await;
    combine(interaction, screen.close())
}
async fn screen_loop(c: &Client, info: &Info) -> Result<u64> {
    let mut out = io::stdout();
    c.view(0)?;
    let mut screen = Terminal {
        history: info.summary(),
        ..Terminal::default()
    };
    loop {
        let page = screen.refresh(&mut out, c, &info.session)?;
        if !event::poll(Duration::from_millis(50))? {
            tokio::task::yield_now().await;
            continue;
        }
        if screen.handle(c, event::read()?, page)? {
            return Ok(screen.cursor);
        }
        screen.last = None;
    }
}

#[derive(PartialEq)]
struct Frame {
    cursor: u64,
    status: String,
    hint: String,
    shortcuts: &'static str,
    draft_bytes: usize,
    size: (u16, u16),
}

impl Frame {
    fn new(view: &View, size: (u16, u16)) -> Self {
        let can_request_stop =
            view.owner && matches!(view.phase, Phase::Running | Phase::Pending(_));
        Self {
            cursor: view.cursor,
            status: status(view),
            hint: hint(view),
            shortcuts: shortcuts::row(size.0, can_request_stop),
            draft_bytes: view.draft.len(),
            size,
        }
    }
}

#[derive(Default)]
struct Terminal {
    history: String,
    cursor: u64,
    input: String,
    error: String,
    scroll: usize,
    last: Option<Frame>,
}

impl Terminal {
    fn refresh(&mut self, out: &mut impl Write, client: &Client, session: &str) -> Result<usize> {
        let view = client.view(self.cursor)?;
        let frame = Frame::new(&view, size()?);
        let page = usize::from(frame.size.1.saturating_sub(5)).max(1);
        if self.last.as_ref() != Some(&frame) {
            self.draw(out, &view, session, &frame, page)?;
            self.last = Some(frame);
        }
        Ok(page)
    }

    fn draw(
        &mut self,
        out: &mut impl Write,
        v: &View,
        session: &str,
        frame: &Frame,
        page: usize,
    ) -> Result<()> {
        if self.cursor != v.cursor {
            self.history.push_str(&lines(v, ""));
            self.cursor = v.cursor;
        }
        let (cols, rows) = frame.size;
        let w = usize::from(cols.saturating_sub(1)).max(1);
        let mut visible = wrap(&self.history, w);
        visible.extend(wrap(&safe(&v.draft), w));
        self.scroll = self.scroll.min(visible.len().saturating_sub(page));
        let end = visible.len().saturating_sub(self.scroll);
        queue!(
            out,
            cursor::Hide,
            Clear(ClearType::All),
            cursor::MoveTo(0, 0),
            SetForegroundColor(Color::Cyan),
            Print(clip(
                &format!("LOUSHANG   /   Coding     {}", safe(session)),
                w
            )),
            ResetColor
        )?;
        for (i, row) in visible[end.saturating_sub(page)..end].iter().enumerate() {
            queue!(out, cursor::MoveTo(0, i as u16 + 1), Print(row))?
        }
        let tip = if self.error.is_empty() {
            &frame.hint
        } else {
            &self.error
        };
        let input_view = wrap(&safe(&self.input), w.saturating_sub(3).max(1))
            .pop()
            .unwrap_or_default();
        queue!(
            out,
            cursor::MoveTo(0, rows.saturating_sub(4)),
            SetForegroundColor(Color::Cyan),
            Print(clip(&frame.status, w)),
            cursor::MoveTo(0, rows.saturating_sub(3)),
            SetForegroundColor(Color::Yellow),
            Print(clip(tip, w)),
            cursor::MoveTo(0, rows.saturating_sub(1)),
            ResetColor,
            Print(frame.shortcuts),
            cursor::MoveTo(0, rows.saturating_sub(2)),
            Print("> "),
            Print(&input_view),
            cursor::MoveTo((input_view.width() + 2) as u16, rows.saturating_sub(2)),
            cursor::Show
        )?;
        out.flush()?;

        Ok(())
    }

    fn handle(&mut self, client: &Client, event: Event, page: usize) -> Result<bool> {
        match event {
            Event::Paste(paste) if self.input.len() + paste.len() <= MAX_MESSAGE_BYTES => {
                self.input.push_str(&paste.replace(['\n', '\r'], " "));
            }
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                self.error.clear();
                if let KeyCode::Char(ch) = key.code {
                    return Ok(self.type_char(ch, key.modifiers));
                }
                return self.press(client, key.code, page);
            }
            _ => {}
        }
        Ok(false)
    }

    fn type_char(&mut self, ch: char, modifiers: KeyModifiers) -> bool {
        if ch == 'c' && modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        if !ch.is_control() && self.input.len() + ch.len_utf8() <= MAX_MESSAGE_BYTES {
            self.input.push(ch);
        }
        false
    }

    fn press(&mut self, client: &Client, key: KeyCode, page: usize) -> Result<bool> {
        match key {
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Esc => {
                self.input.clear();
                client.cancel()?;
            }
            KeyCode::PageUp => self.scroll = self.scroll.saturating_add(page),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_sub(page),
            KeyCode::Enter => return Ok(self.enter(client)),
            _ => {}
        }
        Ok(false)
    }

    fn enter(&mut self, client: &Client) -> bool {
        match submit(client, &self.input) {
            Ok(true) => return true,
            Ok(false) => {
                self.input.clear();
                self.scroll = 0;
            }
            Err(e) => self.error = e,
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn shortcuts_follow_the_writer_and_participate_in_redraw() {
        let mut view = View {
            cursor: 0,
            lines: vec![],
            phase: Phase::Idle,
            note_recorded: false,
            draft: String::new(),
            preview: None,
            status: String::new(),
            owner: true,
            work: Default::default(),
        };
        let mut idle = Frame::new(&view, (48, 16));
        assert_eq!(idle.shortcuts, "Enter 提交  Esc 清空  Ctrl+C 退出");
        view.phase = Phase::Running;
        let running = Frame::new(&view, idle.size);
        assert_eq!(
            running.shortcuts,
            "Enter 提交  Esc 清空并请求停止  Ctrl+C 退出"
        );
        idle.hint.clone_from(&running.hint);
        assert!(idle != running);
        view.phase = Phase::Pending(7);
        assert_eq!(Frame::new(&view, idle.size).shortcuts, running.shortcuts);
        view.owner = false;
        assert_eq!(Frame::new(&view, idle.size).shortcuts, idle.shortcuts);
        view.owner = true;
        view.phase = Phase::Stopping;
        assert_eq!(Frame::new(&view, idle.size).shortcuts, idle.shortcuts);
    }

    #[test]
    fn full_input_still_accepts_quit_but_never_splits_a_character() {
        let mut screen = Terminal {
            input: "x".repeat(MAX_MESSAGE_BYTES - 1),
            ..Terminal::default()
        };
        assert!(!screen.type_char('字', KeyModifiers::NONE));
        assert!(!screen.type_char('c', KeyModifiers::NONE));
        assert_eq!(screen.input.len(), MAX_MESSAGE_BYTES);
        assert!(screen.input.ends_with('c'));
        assert!(screen.type_char('c', KeyModifiers::CONTROL));
        assert_eq!(screen.input.len(), MAX_MESSAGE_BYTES);
    }
    #[test]
    fn exact_length_crlf_eof_and_bound_on_unterminated_input() {
        let row = "é".repeat(MAX_MESSAGE_BYTES / 2);
        let mut source = Cursor::new(format!("{row}\r\n{row}"));
        assert_eq!(read_input(&mut source).unwrap(), Some(row.clone()));
        assert_eq!(read_input(&mut source).unwrap(), Some(row));
        assert_eq!(received(Some(read_input(&mut source))).unwrap(), None);
        let mut too_long = Cursor::new(vec![b'x'; MAX_MESSAGE_BYTES * 2]);
        assert_eq!(
            read_input(&mut too_long).unwrap_err().kind(),
            io::ErrorKind::InvalidData
        );
        assert_eq!(too_long.position(), (MAX_MESSAGE_BYTES + 2) as u64);
    }
    #[test]
    fn lost_input_is_an_error() {
        let failed = || io::Error::other("private-marker");
        assert!(received(None).is_err());
        assert!(
            !received(Some(Err(failed())))
                .unwrap_err()
                .to_string()
                .contains("private-marker")
        );
    }
}

#[cfg(test)]
mod presentation {
    use super::*;
    use loushang::{
        apphost::{Line, Phase},
        harness::work::{Stage, Work},
    };

    #[test]
    fn transcript_keeps_labels_safe_text_and_only_skips_the_streamed_prefix_once() {
        let mut view = View {
            cursor: 0,
            lines: vec![],
            phase: Phase::Idle,
            note_recorded: false,
            draft: String::new(),
            preview: None,
            status: "状态".into(),
            owner: true,
            work: Work::default(),
        };
        for (kind, label) in [
            ("user", "我"),
            ("assistant", "助手"),
            ("read", "读取"),
            ("denied", "拒绝"),
            ("proposal", "请核对"),
            ("decision", "审批"),
            ("failed", "未通过"),
            ("result", "执行结果"),
            ("stop", "停止"),
            ("title", "会话标题"),
            ("note", "用户备注"),
            ("settled", "执行方确认"),
            ("finish", "结束"),
            ("input_commit", "本地收录"),
            ("future", "记录"),
        ] {
            view.lines = vec![Line {
                sequence: 4,
                kind: kind.into(),
                text: "a\x1b".into(),
            }];
            assert_eq!(lines(&view, ""), format!("\n#4 {label}  a\\u{{1b}}\n"));
        }
        let assistant = Line {
            sequence: 5,
            kind: "assistant".into(),
            text: "已经完成".into(),
        };
        view.lines = vec![
            assistant.clone(),
            Line {
                sequence: 6,
                ..assistant
            },
            Line {
                sequence: 7,
                kind: "result".into(),
                text: r#"{"diff":"A","output":"B"}"#.into(),
            },
            Line {
                sequence: 8,
                kind: "failed".into(),
                text: r#"{"output":"C"}"#.into(),
            },
        ];
        assert_eq!(
            lines(&view, "已经"),
            "完成  [助手 #5]\n\n#6 助手  已经完成\n\n#7 执行结果  已写入\nA\n\n#8 未通过  C\n"
        );
        for (stage, label) in [
            (Stage::Open, ""),
            (Stage::Changed, "已修改，尚未验证"),
            (Stage::Stale, "文件已变，验证已失效"),
            (Stage::Verified, "修复已验证 · 基线 #1 · 复测 #2"),
        ] {
            view.work = Work {
                stage,
                baseline: Some(1),
                check: Some(2),
                ..Work::default()
            };
            assert_eq!(status(&view), format!("状态  {label}"));
        }
    }
}
