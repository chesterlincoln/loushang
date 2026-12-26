//! Redacted activity timelines for authorized recipients. Even the number,
//! order and outcome of actions can be sensitive. No storage or transfer here.
use crate::harness::{Action, Disposition, SessionSnapshot, State};
use std::fmt::{self, Write};

/// A standalone static page or a versioned JSON object per line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Html,
    JsonLines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExportError {
    Capacity,
    Encoding,
}
impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Capacity => "activity report exceeds size limit",
            Self::Encoding => "cannot encode activity report",
        })
    }
}
impl std::error::Error for ExportError {}

const LIMIT: usize = 4 * 1024 * 1024;
struct Output {
    text: String,
    remaining: usize,
}
impl Write for Output {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.remaining = self.remaining.checked_sub(text.len()).ok_or(fmt::Error)?;
        self.text.push_str(text);
        Ok(())
    }
}

struct Label {
    code: &'static str,
    caption: &'static str,
    reference: Option<u64>,
}
impl Label {
    fn new(code: &'static str, caption: &'static str) -> Self {
        Self {
            code,
            caption,
            reference: None,
        }
    }
    fn referencing(mut self, sequence: u64) -> Self {
        self.reference = Some(sequence);
        self
    }
}

// Keep all source strings, including call IDs and names, outside both renderers.
fn event(action: &Action) -> Label {
    use Action::*;
    let label = Label::new;
    match action {
        Rename { .. } => label("rename", "更改标题"),
        Begin { .. } => label("input", "用户输入"),
        Assistant { calls, .. } if calls.is_empty() => label("reply", "模型答复"),
        Assistant { .. } => label("tools", "请求工具"),
        Observe { failed: false, .. } => label("observation_ok", "观测成功"),
        Observe { failed: true, .. } => label("observation_failed", "观测失败"),
        Propose { .. } => label("proposal", "申请操作"),
        Decide {
            proposal, approve, ..
        } => if *approve {
            label("approved", "批准")
        } else {
            label("refused", "拒绝")
        }
        .referencing(*proposal),
        Result { failed: false, .. } => label("result_ok", "执行成功"),
        Result { failed: true, .. } => label("result_failed", "执行失败"),
        Finish { success: true, .. } => label("turn_completed", "回合完成"),
        Finish { success: false, .. } => label("turn_unsuccessful", "回合未成功"),
        Interrupt => label("interrupted", "中断"),
        Note { .. } => label("note", "用户备注"),
        Resolve { .. } => label("legacy_resolution", "旧版人工解除，未经执行方确认"),
        Settled {
            decision, outcome, ..
        } => match outcome {
            Disposition::NotStarted => label("confirmed_not_started", "执行方确认未启动"),
            Disposition::Succeeded => label("confirmed_success", "执行方确认成功"),
            Disposition::Failed => label("confirmed_failure", "执行方确认失败"),
            Disposition::Cancelled => label("confirmed_cancelled", "执行方确认已取消"),
        }
        .referencing(*decision),
    }
}

fn phase(state: &State) -> Label {
    match state {
        State::Idle => Label::new("idle", "空闲"),
        State::Running => Label::new("running", "运行中"),
        State::Pending(_) => Label::new("pending", "等待审批"),
        State::Executing(_) => Label::new("executing", "执行中"),
        State::Unresolved(_) => Label::new("unresolved", "结果未知，待原执行方核实"),
    }
}

/// Produce a complete activity report of at most 4 MiB at the selected revision.
/// Never restores a writer or includes raw text. Check disclosure rights before
/// sharing. Recheck freshness separately if a current version is required.
pub fn export(snapshot: &SessionSnapshot, format: Format) -> Result<String, ExportError> {
    render(snapshot, format, LIMIT)
}

fn render(snapshot: &SessionSnapshot, format: Format, limit: usize) -> Result<String, ExportError> {
    let mut out = Output {
        text: String::new(),
        remaining: limit,
    };
    let entries = snapshot.since(0).map_err(|_| ExportError::Encoding)?;
    let legacy = entries
        .iter()
        .any(|e| matches!(e.action, Action::Resolve { .. }));
    let state = phase(snapshot.state());
    let revision = snapshot.revision();
    match format {
        Format::Html => {
            write!(out,r#"<!doctype html><html lang="zh"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'"><title>会话活动</title></head><body><h1>会话活动</h1><p>非权威副本 · 记录至 {revision} · {} ({})</p><p>仅反映可见记录，不证明落盘、实际效果或交付。批准不代表成功。</p><p>已省略身份、标题、正文、工具细节、备注、时间和关联资源。</p>"#,state.caption,state.code).map_err(|_|ExportError::Capacity)?;
            if legacy {
                out.write_str("<p>含旧版人工解除，仅供历史查看。</p>")
                    .map_err(|_| ExportError::Capacity)?;
            }
            out.write_str("<ol>").map_err(|_| ExportError::Capacity)?;
        }
        Format::JsonLines => {
            let header = serde_json::json!({
                "format":"loushang.activity.v1","authoritative":false,"revision":revision,
                "state":state.code,"legacy_resolution":legacy,
                "omitted":["identities","titles","messages","tool_details","notes","times","resources"]
            });
            writeln!(out, "{header}").map_err(|_| ExportError::Capacity)?;
        }
    }
    for entry in entries {
        let label = event(&entry.action);
        let seq = entry.sequence;
        match format {
            Format::Html => {
                write!(out, "<li>{}", label.caption).map_err(|_| ExportError::Capacity)?;
                if let Some(reference) = label.reference {
                    write!(out, " #{reference}").map_err(|_| ExportError::Capacity)?;
                }
                out.write_str("</li>").map_err(|_| ExportError::Capacity)?;
            }
            Format::JsonLines => {
                let mut row = serde_json::json!({"sequence":seq,"event":label.code});
                if let Some(reference) = label.reference {
                    row["reference"] = reference.into();
                }
                writeln!(out, "{row}").map_err(|_| ExportError::Capacity)?;
            }
        }
    }
    if format == Format::Html {
        out.write_str("</ol></body></html>")
            .map_err(|_| ExportError::Capacity)?;
    }
    Ok(out.text)
}

#[cfg(test)]
#[test]
fn capacity_includes_multibyte_text_and_the_complete_terminator() {
    use crate::harness::{Binding, Session};
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let b = Binding {
        session: "s".into(),
        product: "p".into(),
        model: "m".into(),
        workspace: "w".into(),
    };
    let mut s = Session::open(dir.path(), b.clone()).unwrap();
    s.rename("one", 0, "secret").unwrap();
    let view = Session::inspect(dir.path(), &b).unwrap().unwrap();
    for format in [Format::Html, Format::JsonLines] {
        let expected = export(&view, format).unwrap();
        assert_eq!(render(&view, format, expected.len()).unwrap(), expected);
        for n in [0, 1, expected.len() / 2, expected.len() - 1] {
            assert_eq!(render(&view, format, n), Err(ExportError::Capacity));
        }
    }
}
