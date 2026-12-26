use loushang::{
    harness::{Action::*, Binding, Session, SessionSnapshot},
    production::transcript::{Format::*, export},
};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
fn session(secret: &str) -> (tempfile::TempDir, Session) {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let b = Binding {
        session: secret.into(),
        product: secret.into(),
        workspace: secret.into(),
        model: secret.into(),
    };
    let s = Session::open(dir.path(), b).unwrap();
    (dir, s)
}
fn draft(secret: &str) -> SessionSnapshot {
    let (dir, mut s) = session(secret);
    let text = format!("<script>{secret}</script>\n#{}", secret.len());
    s.rename(secret, 0, secret).unwrap();
    for (i, a) in [
        Begin {
            prompt: text.clone(),
        },
        Assistant {
            text: text.clone(),
            calls: vec![secret.into()],
        },
        Propose {
            call: secret.into(),
            summary: text.clone(),
            version: secret.into(),
            expires: 2000,
        },
        Decide {
            proposal: 4,
            approve: true,
            version: secret.into(),
            now: secret.len() as u64,
        },
        Interrupt,
        Note { note: text },
    ]
    .into_iter()
    .enumerate()
    {
        s.apply(&format!("{secret}-{i}"), a).unwrap();
    }
    Session::inspect(dir.path(), s.binding()).unwrap().unwrap()
}
fn rows(data: &str) -> Vec<Value> {
    assert!(data.ends_with('\n'));
    data.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}
#[test]
fn identical_activity_hides_every_secret_and_keeps_the_approval_reference() {
    let one = draft("unshared-private");
    let other = draft("other");
    for format in [JsonLines, Html] {
        let a = export(&one, format).unwrap();
        assert_eq!(a, export(&other, format).unwrap());
        assert!(!a.contains("unshared-private"));
        assert!(!a.contains("script"));
    }
    let data = rows(&export(&one, JsonLines).unwrap());
    assert_eq!(data.len(), 8);
    assert_eq!(
        data[0],
        json!({"format":"loushang.activity.v1","authoritative":false,"revision":7,"state":"unresolved","legacy_resolution":false,"omitted":["identities","titles","messages","tool_details","notes","times","resources"]})
    );
    for (i, event) in [
        "rename",
        "input",
        "tools",
        "proposal",
        "approved",
        "interrupted",
        "note",
    ]
    .into_iter()
    .enumerate()
    {
        let mut expected = json!({"sequence":i+1,"event":event});
        if i == 4 {
            expected["reference"] = json!(4)
        }
        assert_eq!(data[i + 1], expected);
    }
    let html = export(&one, Html).unwrap();
    for text in [
        "非权威副本",
        "省略",
        "批准 #4",
        "中断",
        "用户备注",
        "unresolved",
    ] {
        assert!(html.contains(text));
    }
    assert_eq!(html.matches("<li>").count(), 7);
}
#[test]
fn selected_revision_does_not_follow_the_writer() {
    let (dir, mut s) = session("private");
    let snapshot = Session::inspect(dir.path(), s.binding()).unwrap().unwrap();
    let before = export(&snapshot, JsonLines).unwrap();
    s.apply(
        "after",
        Begin {
            prompt: "private".into(),
        },
    )
    .unwrap();
    assert_eq!(before, export(&snapshot, JsonLines).unwrap());
    assert_eq!(rows(&before).len(), 1);
    assert_eq!(rows(&before)[0]["revision"], 0);
    let current = Session::inspect(dir.path(), s.binding()).unwrap().unwrap();
    assert_eq!(
        rows(&export(&current, JsonLines).unwrap())[0]["state"],
        "running"
    );
    assert_eq!(s.since(0).unwrap().len(), 1);
}

fn replay(actions: Vec<loushang::harness::Action>, format: u32) -> SessionSnapshot {
    use loushang::harness::Entry;
    use sha2::{Digest, Sha256};
    let (dir, s) = session("confidential");
    let binding = s.binding().clone();
    drop(s);
    let entries: Vec<_> = actions
        .into_iter()
        .enumerate()
        .map(|(i, action)| Entry {
            op: format!("confidential-{i}"),
            action,
            sequence: i as u64 + 1,
        })
        .collect();
    let digest = format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&(&binding, &entries)).unwrap())
    );
    let log = json!({"binding":binding,"format":format,"entries":entries,"digest":digest});
    std::fs::write(dir.path().join("confidential.json"), log.to_string()).unwrap();
    Session::inspect(dir.path(), &binding).unwrap().unwrap()
}
fn approval() -> Vec<loushang::harness::Action> {
    vec![
        Begin {
            prompt: "confidential".into(),
        },
        Assistant {
            text: "confidential".into(),
            calls: vec!["confidential".into()],
        },
        Propose {
            call: "confidential".into(),
            summary: "confidential".into(),
            version: "confidential".into(),
            expires: 7,
        },
        Decide {
            proposal: 3,
            approve: true,
            version: "confidential".into(),
            now: 1,
        },
    ]
}
#[test]
fn distinguishes_unconfirmed_effects_from_historical_and_executor_outcomes() {
    use loushang::harness::Disposition::*;
    let mut chain = approval();
    for (len, phase) in [(3, "pending"), (4, "executing")] {
        let view = replay(chain[..len].to_vec(), 1);
        let data = rows(&export(&view, JsonLines).unwrap());
        assert_eq!(data[0]["state"], phase);
        assert_eq!(data[0]["legacy_resolution"], false);
        assert!(!export(&view, Html).unwrap().contains("confidential"));
    }
    chain.push(Interrupt);
    for (outcome, kind) in [
        (NotStarted, "confirmed_not_started"),
        (Succeeded, "confirmed_success"),
        (Failed, "confirmed_failure"),
        (Cancelled, "confirmed_cancelled"),
    ] {
        let mut actions = chain.clone();
        actions.push(Settled {
            call: "confidential".into(),
            decision: 4,
            outcome,
        });
        let view = replay(actions, 2);
        let result = rows(&export(&view, JsonLines).unwrap());
        assert_eq!(result[6], json!({"sequence":6,"event":kind,"reference":4}));
        assert_eq!(result[0]["state"], "idle");
        assert!(!export(&view, Html).unwrap().contains("confidential"));
    }
    chain.push(Resolve {
        note: "confidential".into(),
    });
    let view = replay(chain, 1);
    let result = rows(&export(&view, JsonLines).unwrap());
    assert_eq!(result[0]["legacy_resolution"], true);
    assert_eq!(result[6], json!({"sequence":6,"event":"legacy_resolution"}));
    assert!(export(&view, Html).unwrap().contains("仅供历史查看"));
}
#[test]
fn tool_failures_and_rejections_do_not_become_success() {
    for failed in [false, true] {
        let mut actions = approval();
        actions.push(Result {
            call: "confidential".into(),
            content: "confidential".into(),
            failed,
        });
        actions.push(Assistant {
            text: String::new(),
            calls: vec!["next".into(), "last".into()],
        });
        actions.push(Observe {
            call: "next".into(),
            content: "confidential".into(),
            failed,
        });
        actions.push(Propose {
            call: "last".into(),
            version: "v".into(),
            summary: "confidential".into(),
            expires: 7,
        });
        actions.push(Decide {
            proposal: 8,
            approve: false,
            version: "v".into(),
            now: 12,
        });
        actions.push(Assistant {
            text: "confidential".into(),
            calls: vec![],
        });
        actions.push(Finish {
            success: !failed,
            reason: "confidential".into(),
        });
        let view = replay(actions, 1);
        let result = rows(&export(&view, JsonLines).unwrap());
        assert_eq!(
            result[5]["event"],
            if failed { "result_failed" } else { "result_ok" }
        );
        assert_eq!(
            result[7]["event"],
            if failed {
                "observation_failed"
            } else {
                "observation_ok"
            }
        );
        assert_eq!(
            result[9],
            json!({"event":"refused","reference":8,"sequence":9})
        );
        assert_eq!(result[10]["event"], "reply");
        assert_eq!(
            result[11]["event"],
            if failed {
                "turn_unsuccessful"
            } else {
                "turn_completed"
            }
        );
        for format in [JsonLines, Html] {
            assert!(!export(&view, format).unwrap().contains("confidential"));
        }
    }
}
#[test]
fn ordinary_record_limit_and_closeout_are_not_truncated() {
    let mut items = (0..8191)
        .map(|expected| Rename {
            expected,
            name: "confidential".into(),
        })
        .collect::<Vec<_>>();
    items.push(Begin {
        prompt: "confidential".into(),
    });
    items.push(Interrupt);
    let view = replay(items, 3);
    let data = export(&view, JsonLines).unwrap();
    assert!(data.len() <= 4 * 1024 * 1024);
    let report = rows(&data);
    assert_eq!(report.len(), 8194);
    assert_eq!(report[8193], json!({"event":"interrupted","sequence":8193}));
    let html = export(&view, Html).unwrap();
    assert_eq!(html.matches("<li>").count(), 8193);
    assert!(html.len() <= 4 * 1024 * 1024);
}

#[test]
fn exported_page_is_static_and_unresolved_notes_are_not_a_result() {
    let page = export(&draft("draft-secret"), Html).unwrap();
    assert!(page.contains("结果未知，待原执行方核实"));
    assert!(page.contains("default-src 'none'"));
    assert!(page.ends_with("</ol></body></html>"));
    for markup in [
        "<script", "<style", "<link", "href", "src=", "<form", "<iframe", "<img", "http:",
        "https:", "<a ",
    ] {
        assert!(!page.contains(markup));
    }
    let items = page.split_once("<ol>").unwrap().1;
    assert_eq!(
        items,
        "<li>更改标题</li><li>用户输入</li><li>请求工具</li><li>申请操作</li><li>批准 #4</li><li>中断</li><li>用户备注</li></ol></body></html>"
    );
}

#[test]
fn application_can_export_the_original_view_while_work_continues() {
    let (dir, mut writer) = session("local");
    writer.rename("original", 0, "private").unwrap();
    let view = Session::inspect(dir.path(), writer.binding())
        .unwrap()
        .unwrap();
    let stable = export(&view, JsonLines).unwrap();
    let go = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            go.wait();
            for i in 1..=10 {
                writer.rename(&format!("step-{i}"), i, "secret").unwrap();
            }
        });
        go.wait();
        for _ in 0..100 {
            assert_eq!(export(&view, JsonLines).unwrap(), stable);
        }
    });
    assert_eq!(view.revision(), 1);
    assert_eq!(writer.since(0).unwrap().len(), 11);
    assert_eq!(export(&view, JsonLines).unwrap(), stable);
}
