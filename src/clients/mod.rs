//! Shared presentation and explicit user intent. No direct access to execution.
use crate::apphost::{Phase, View};
#[derive(Debug, PartialEq, Eq)]
pub enum Intent {
    Send(String),
    Decide(u64, bool),
    Resolve(String),
    Cancel,
    Quit,
}
pub fn parse(s: &str) -> Result<Intent, &'static str> {
    let s = s.trim();
    if s.is_empty() || s.len() > 16384 {
        return Err("消息需要 1 至 16384 字节");
    }
    if !s.starts_with(':') {
        return Ok(Intent::Send(s.into()));
    }
    let (op, rest) = s.split_once(' ').unwrap_or((s, ""));
    match op {
        ":yes" | ":no" => rest
            .parse::<u64>()
            .ok()
            .filter(|id| *id > 0)
            .map(|id| Intent::Decide(id, op == ":yes"))
            .ok_or("请输入当前审批序号"),
        ":resolve" if !rest.trim().is_empty() => Ok(Intent::Resolve(rest.into())),
        ":quit" if rest.is_empty() => Ok(Intent::Quit),
        ":cancel" if rest.is_empty() => Ok(Intent::Cancel),
        _ => Err("无法识别，请检查命令"),
    }
}
pub fn hint(v: &View) -> String {
    if !v.owner {
        return "仅查看".into();
    }
    match v.phase {
        Phase::Pending(id) => format!("核对提案 #{id} 后输入 :yes {id} 批准或 :no {id} 拒绝"),
        Phase::Running => "处理中 · :cancel 取消".into(),
        Phase::Stopping => "正在回收任务，请稍候".into(),
        Phase::Unresolved if v.note_recorded => "等待执行方确认 · :quit 退出".into(),
        Phase::Unresolved => "等待执行方确认 · :resolve 备注（限一次）".into(),
        Phase::Fault => "请退出并重开核实记录".into(),
        Phase::Idle => "输入任务 · :quit 退出".into(),
        Phase::Closed => "已关闭".into(),
    }
}
pub fn safe(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c != '\n' && (c.is_control() || c.escape_debug().len() > 2) {
                c.escape_unicode().to_string()
            } else {
                c.to_string()
            }
        })
        .collect()
}
pub fn transcript(v: &View) -> String {
    let mut lines = String::new();
    for l in &v.lines {
        lines.push_str(&format!(
            "#{} {}\n{}\n",
            l.sequence,
            safe(&l.kind),
            safe(&l.text)
        ));
    }
    lines
}
