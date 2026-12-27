//! Rendering is independent of live queue state and replay bookkeeping.
use super::Line;
use crate::harness::{Action, Disposition, Entry, inputs::Lane};

pub(super) fn line(entry: &Entry) -> Line {
    let (kind, text) = match &entry.action {
        Action::Input(commit) => {
            let message = match commit.lane() {
                Lane::Steering => "本地已收录补充要求，模型是否收到尚不确定",
                Lane::FollowUp => "本地已收录后续请求，模型是否收到尚不确定",
            };
            ("input_commit", message.into())
        }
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
    fn local_input_advances_history_without_claiming_delivery_or_ending_the_turn() {
        use crate::{
            apphost::{
                Phase,
                service::{Inner, Scope},
            },
            harness::{
                Binding, Session,
                inputs::{Change, Request},
            },
        };
        use std::os::unix::fs::PermissionsExt;

        let dir = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let mut session = Session::open(
            dir.path(),
            Binding {
                session: "review".into(),
                product: "plan".into(),
                workspace: "local".into(),
                model: "reader".into(),
            },
        )
        .unwrap();
        session.create_inputs().unwrap();
        session
            .apply(
                "user/start",
                Action::Begin {
                    prompt: "start".into(),
                },
            )
            .unwrap();
        for (lane, id, seq, expected) in [
            (
                Lane::Steering,
                "private-a",
                3,
                "本地已收录补充要求，模型是否收到尚不确定",
            ),
            (
                Lane::FollowUp,
                "private-b",
                5,
                "本地已收录后续请求，模型是否收到尚不确定",
            ),
        ] {
            let request = Request {
                id: id.into(),
                operator: "private-operator".into(),
                change: Change::Submit {
                    lane,
                    configuration: "private-config".into(),
                    text: "private-text".into(),
                },
            };
            let base = session.inputs().unwrap();
            session.change_inputs(&base, request.clone()).unwrap();
            session
                .apply(
                    id,
                    Action::Assistant {
                        text: "ready".into(),
                        calls: vec![],
                    },
                )
                .unwrap();
            let base = session.inputs().unwrap();
            assert_eq!(session.commit_input(&base, &request), Ok(seq));
            let view = Inner::restore(Scope::Unbound, &session, (Phase::Running, "处理中".into()))
                .unwrap();
            let item = view.lines.last().unwrap();
            assert_eq!(view.cursor_after(seq - 1), Ok(seq));
            assert_eq!(item.kind, "input_commit");
            assert_eq!(item.text, expected);
            assert_eq!(view.phase, Phase::Running);
            assert_eq!(view.status.label(), "处理中");
            assert_eq!(view.prompts.len(), 1);
            assert_eq!(view.can_submit("start", "start"), Ok(false));
            assert!(view.answers.is_empty());
            assert!(!view.note);
        }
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
