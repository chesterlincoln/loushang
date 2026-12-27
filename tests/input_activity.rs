use loushang::harness::{
    Action, Binding, Session, SessionDirectory, SessionSnapshot,
    inputs::{Change, Lane, Request},
};
use loushang::production::transcript::{Format, export};
use std::os::unix::fs::PermissionsExt;

fn queued_input(secret: &str, lane: Lane) -> (tempfile::TempDir, Session, Request) {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: secret.into(),
        product: "plan".into(),
        workspace: "local".into(),
        model: "offline".into(),
    };
    let mut writer = SessionDirectory::scan(dir.path())
        .unwrap()
        .create(binding)
        .unwrap();
    writer.create_inputs().unwrap();
    writer
        .apply(
            "start",
            Action::Begin {
                prompt: secret.into(),
            },
        )
        .unwrap();
    let request = Request {
        id: secret.into(),
        operator: secret.into(),
        change: Change::Submit {
            lane,
            text: format!("<private>{secret}</private>"),
            configuration: secret.into(),
        },
    };
    let base = writer.inputs().unwrap();
    writer.change_inputs(&base, request.clone()).unwrap();
    (dir, writer, request)
}

fn inspect(dir: &tempfile::TempDir, writer: &Session) -> SessionSnapshot {
    Session::inspect(dir.path(), writer.binding())
        .unwrap()
        .unwrap()
}

fn snapshots(secret: &str, lane: Lane) -> (SessionSnapshot, SessionSnapshot) {
    let (dir, mut writer, request) = queued_input(secret, lane);
    writer
        .apply(
            "answer",
            Action::Assistant {
                text: secret.into(),
                calls: vec![],
            },
        )
        .unwrap();
    let queued = inspect(&dir, &writer);
    let ready = writer.inputs().unwrap();
    assert_eq!(writer.commit_input(&ready, &request).unwrap(), 3);
    writer.apply("stop", Action::Interrupt).unwrap();
    (queued, inspect(&dir, &writer))
}

// The old reader checks the format before interpreting any event.
fn v1_rows(report: &str) -> Option<std::str::Lines<'_>> {
    let mut lines = report.lines();
    let header: serde_json::Value = serde_json::from_str(lines.next()?).ok()?;
    (header["format"] == "loushang.activity.v1").then_some(lines)
}

#[test]
fn queued_only_retains_both_original_reports_byte_for_byte() {
    let (before, _) = snapshots("scope", Lane::Steering);
    let json = export(&before, Format::JsonLines).unwrap();
    assert_eq!(
        json,
        r#"{"authoritative":false,"format":"loushang.activity.v1","legacy_resolution":false,"omitted":["identities","titles","messages","tool_details","notes","times","resources"],"revision":2,"state":"running"}
{"event":"input","sequence":1}
{"event":"reply","sequence":2}
"#
    );
    assert_eq!(v1_rows(&json).unwrap().count(), 2);
    assert_eq!(
        export(&before, Format::Html).unwrap(),
        r#"<!doctype html><html lang="zh"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'"><title>会话活动</title></head><body><h1>会话活动</h1><p>非权威副本 · 记录至 2 · 运行中 (running)</p><p>仅反映可见记录，不证明落盘、实际效果或交付。批准不代表成功。</p><p>已省略身份、标题、正文、工具细节、备注、时间和关联资源。</p><ol><li>用户输入</li><li>模型答复</li></ol></body></html>"#
    );
}

#[test]
fn local_input_is_a_distinct_redacted_event_in_both_formats() {
    let (_, steering) = snapshots("scope", Lane::Steering);
    let (_, follow_up) = snapshots("next-task", Lane::FollowUp);
    let json = export(&steering, Format::JsonLines).unwrap();
    assert_eq!(json, export(&follow_up, Format::JsonLines).unwrap());
    assert!(v1_rows(&json).is_none());
    assert_eq!(
        json,
        r#"{"authoritative":false,"format":"loushang.activity.v2","legacy_resolution":false,"omitted":["identities","titles","messages","tool_details","notes","times","resources"],"revision":4,"state":"idle"}
{"event":"input","sequence":1}
{"event":"reply","sequence":2}
{"event":"input_committed","sequence":3}
{"event":"interrupted","sequence":4}
"#
    );
    let html = export(&steering, Format::Html).unwrap();
    assert_eq!(html, export(&follow_up, Format::Html).unwrap());
    assert!(html.ends_with("<ol><li>用户输入</li><li>模型答复</li><li>本地会话已收录输入，模型接收情况未知</li><li>中断</li></ol></body></html>"));
}

fn after_tool(secret: &str) -> (SessionSnapshot, SessionSnapshot) {
    let (dir, mut writer, request) = queued_input(secret, Lane::Steering);
    let actions = [
        Action::Assistant {
            text: secret.into(),
            calls: vec![secret.into()],
        },
        Action::Propose {
            call: secret.into(),
            summary: secret.into(),
            version: secret.into(),
            expires: 7,
        },
        Action::Decide {
            proposal: 3,
            approve: true,
            version: secret.into(),
            now: 1,
        },
        Action::Result {
            call: secret.into(),
            content: secret.into(),
            failed: false,
        },
    ];
    for (i, action) in actions.into_iter().enumerate() {
        writer.apply(&format!("{secret}-{i}"), action).unwrap();
    }
    let before = inspect(&dir, &writer);
    let ready = writer.inputs().unwrap();
    assert_eq!(writer.commit_input(&ready, &request), Ok(6));
    (before, inspect(&dir, &writer))
}

#[test]
fn steering_immediately_after_result_preserves_approval_but_omits_input_details() {
    let (before, after) = after_tool("private-scope");
    let (_, other) = after_tool("different-task");
    let previous = export(&before, Format::JsonLines).unwrap();
    assert_eq!(v1_rows(&previous).unwrap().count(), 5);
    let rows = r#"{"event":"input","sequence":1}
{"event":"tools","sequence":2}
{"event":"proposal","sequence":3}
{"event":"approved","reference":3,"sequence":4}
{"event":"result_ok","sequence":5}
"#;
    assert!(previous.ends_with(rows));
    let json = export(&after, Format::JsonLines).unwrap();
    assert_eq!(json, export(&other, Format::JsonLines).unwrap());
    assert_eq!(
        json,
        format!(
            r#"{{"authoritative":false,"format":"loushang.activity.v2","legacy_resolution":false,"omitted":["identities","titles","messages","tool_details","notes","times","resources"],"revision":6,"state":"running"}}
{rows}{{"event":"input_committed","sequence":6}}
"#
        )
    );
    let html = export(&after, Format::Html).unwrap();
    assert_eq!(html, export(&other, Format::Html).unwrap());
    assert!(!html.contains("private-scope"));
    assert!(!html.to_lowercase().contains("steering"));
    assert!(html.contains("记录至 6 · 运行中 (running)"));
    assert!(html.ends_with("<ol><li>用户输入</li><li>请求工具</li><li>申请操作</li><li>批准 #3</li><li>执行成功</li><li>本地会话已收录输入，模型接收情况未知</li></ol></body></html>"));
}
