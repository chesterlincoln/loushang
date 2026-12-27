//! Rendering is independent of live queue state and replay bookkeeping.
use super::Line;
use crate::harness::{Action, Disposition, Entry};

pub(super) fn line(entry: &Entry) -> Line {
    let (kind, text) = match &entry.action {
        Action::Begin { prompt } => ("user", prompt.clone()),
        Action::Assistant { text, calls } => ("assistant", assistant(text, calls.len())),
        Action::Observe {
            content, failed, ..
        } => outcome(!failed, "read", "denied", content),
        Action::Propose { summary, .. } => ("proposal", summary.clone()),
        Action::Decide { approve, .. } => ("decision", decision(*approve).into()),
        Action::Result {
            content, failed, ..
        } => outcome(!failed, "result", "failed", content),
        Action::Finish { success, reason } => outcome(*success, "finish", "stop", reason),
        Action::Interrupt => ("stop", "上次运行中断".into()),
        Action::Rename { name, .. } => ("title", name.clone()),
        Action::Resolve { note } | Action::Note { note } => ("note", note.clone()),
        Action::Settled {
            decision, outcome, ..
        } => ("settled", settlement(*decision, outcome)),
    };
    Line {
        sequence: entry.sequence,
        kind: kind.into(),
        text,
    }
}

fn assistant(text: &str, count: usize) -> String {
    if text.is_empty() && count != 0 {
        format!("请求使用 {count} 项工具")
    } else {
        text.into()
    }
}

fn outcome(
    success: bool,
    ok: &'static str,
    error: &'static str,
    text: &str,
) -> (&'static str, String) {
    (if success { ok } else { error }, text.into())
}

fn decision(approve: bool) -> &'static str {
    if approve { "已批准" } else { "已拒绝" }
}

fn settlement(decision: u64, outcome: &Disposition) -> String {
    let status = match outcome {
        Disposition::Succeeded => "执行成功",
        Disposition::Failed => "执行失败",
        Disposition::NotStarted => "未启动",
        Disposition::Cancelled => "已取消",
    };
    format!("执行方确认审批 #{decision} 的任务{status}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(action: Action, kind: &str, text: &str) {
        let entry = Entry {
            sequence: 27,
            op: "private".into(),
            action,
        };
        let rendered = line(&entry);
        assert_eq!(rendered.sequence, 27);
        assert_eq!(rendered.kind, kind);
        assert_eq!(rendered.text, text);
    }

    #[test]
    fn history_labels_preserve_origin_even_with_identical_text() {
        use Action::*;
        check(
            Begin {
                prompt: "same".into(),
            },
            "user",
            "same",
        );
        check(
            Assistant {
                text: "same".into(),
                calls: vec![],
            },
            "assistant",
            "same",
        );
        check(
            Assistant {
                text: "".into(),
                calls: vec!["a".into(), "b".into()],
            },
            "assistant",
            "请求使用 2 项工具",
        );
        check(
            Propose {
                call: "a".into(),
                summary: "same".into(),
                version: "v".into(),
                expires: 1,
            },
            "proposal",
            "same",
        );
        check(
            Rename {
                expected: 1,
                name: "same".into(),
            },
            "title",
            "same",
        );
        check(
            Note {
                note: "same".into(),
            },
            "note",
            "same",
        );
        check(
            Resolve {
                note: "same".into(),
            },
            "note",
            "same",
        );
        check(Interrupt, "stop", "上次运行中断");
    }

    #[test]
    fn both_outcomes_are_explicit_and_settlement_is_never_a_decision() {
        use Action::*;
        for (ok, read, effect, end, decision_text) in [
            (true, "read", "result", "finish", "已批准"),
            (false, "denied", "failed", "stop", "已拒绝"),
        ] {
            check(
                Observe {
                    call: "a".into(),
                    content: "same".into(),
                    failed: !ok,
                },
                read,
                "same",
            );
            check(
                Result {
                    call: "a".into(),
                    content: "same".into(),
                    failed: !ok,
                },
                effect,
                "same",
            );
            check(
                Finish {
                    success: ok,
                    reason: "same".into(),
                },
                end,
                "same",
            );
            check(
                Decide {
                    proposal: 3,
                    approve: ok,
                    version: "v".into(),
                    now: 2,
                },
                "decision",
                decision_text,
            );
        }
        for (outcome, label) in [
            (Disposition::Succeeded, "执行成功"),
            (Disposition::Failed, "执行失败"),
            (Disposition::NotStarted, "未启动"),
            (Disposition::Cancelled, "已取消"),
        ] {
            check(
                Settled {
                    decision: 4,
                    call: "a".into(),
                    outcome,
                },
                "settled",
                &format!("执行方确认审批 #4 的任务{label}"),
            );
        }
    }
}
