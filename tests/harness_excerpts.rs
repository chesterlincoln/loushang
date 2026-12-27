use loushang::{
    agent::Exit,
    ai::{self, Message},
    harness::{
        Action, Binding, Session,
        governance::{Run, Start, Turn},
    },
};
#[path = "../examples/excerpts/desk.rs"]
mod desk;
use desk::{Desk, Offline};
use std::{os::unix::fs::PermissionsExt, time::Duration};

fn begin(s: &str) -> Action {
    Action::Begin { prompt: s.into() }
}
fn reply(s: &str) -> Action {
    Action::Assistant {
        text: s.into(),
        calls: vec![],
    }
}
fn end(success: bool) -> Action {
    Action::Finish {
        success,
        reason: "done".into(),
    }
}
fn tool() -> [Action; 2] {
    [
        Action::Assistant {
            text: "正在核对".into(),
            calls: vec!["count".into()],
        },
        Action::Observe {
            call: "count".into(),
            content: "内部结果".into(),
            failed: false,
        },
    ]
}
async fn check(history: Vec<Action>, approved: bool, pairs: &[(&str, &str)]) {
    let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone();
    let root = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "reader".into(),
        product: "notes".into(),
        workspace: "library".into(),
        model: model.id().to_string(),
    };
    let mut session = Session::open(root.path(), binding.clone()).unwrap();
    for (i, action) in history.into_iter().enumerate() {
        let op = format!("old/{i}");
        match action {
            Action::Rename { expected, name } => {
                session.rename(&op, expected, &name).unwrap();
                assert_eq!(session.title(), Some(name.as_str()));
            }
            other => {
                session.apply(&op, other).unwrap();
            }
        }
    }
    let original = session.since(0).unwrap().to_vec();
    drop(session);
    let mut reopened = Session::open(root.path(), binding).unwrap();
    let recovery = reopened.since(original.len() as u64).unwrap();
    if matches!(
        original.last().map(|e| &e.action),
        Some(Action::Assistant { .. })
    ) {
        assert!(matches!(recovery, [entry] if entry.action == Action::Interrupt));
    } else {
        assert!(recovery.is_empty());
    }
    let observer = Offline::default();
    let mut turn = Turn::new(model);
    if approved {
        turn.include_history = true;
    }
    turn.options = ai::CallOptions::with_adapter(observer.clone());
    let mut run = Run {
        session: &mut reopened,
        product: &mut Desk,
        ui: &mut Desk,
        approval_timeout: Duration::from_secs(30),
    };
    let Start::Finished(report) = run.start("next", "继续", turn).await.unwrap() else {
        panic!("expected a fresh run");
    };
    assert_eq!(report.exit, Exit::Complete);
    let mut expected = vec![];
    for (q, a) in pairs {
        expected.push(Message::User(q.to_string()));
        expected.push(Message::AssistantText(a.to_string()));
    }
    expected.push(Message::User("继续".into()));
    assert_eq!(observer.requests().unwrap(), [expected]);
    assert!(reopened.since(0).unwrap().starts_with(&original));
}

#[tokio::test]
async fn an_observation_is_not_a_final_answer() {
    let [call, result] = tool();
    check(
        vec![begin("总数"), reply("初估"), call, result, end(true)],
        true,
        &[],
    )
    .await;
}
#[tokio::test]
async fn final_answer_supersedes_the_estimate() {
    let [call, result] = tool();
    check(
        vec![
            begin("总数"),
            reply("初估"),
            call,
            result,
            reply("确认"),
            end(true),
        ],
        true,
        &[("总数", "确认")],
    )
    .await;
}
#[tokio::test]
async fn interrupted_failed_and_empty_answers_are_ineligible() {
    check(
        vec![
            begin("甲"),
            reply("保留"),
            end(true),
            begin("乙"),
            reply("初估"),
            reply(""),
            end(true),
            begin("丙"),
            reply("初估"),
            end(false),
            begin("丁"),
            reply("初估"),
            Action::Interrupt,
        ],
        true,
        &[("甲", "保留")],
    )
    .await;
}
#[tokio::test]
async fn default_never_selects_an_old_answer() {
    check(vec![begin("甲"), reply("保密"), end(true)], false, &[]).await;
}
#[tokio::test]
async fn choose_four_eligible_pairs_after_exclusions() {
    let [call, result] = tool();
    let text = "数".repeat(4096);
    let mut history = vec![];
    for q in ["甲", "乙", "丙", "丁"] {
        history.extend([begin(q), reply(q), end(true)]);
    }
    history.extend([
        begin("戊"),
        reply("初估"),
        call,
        result,
        end(true),
        begin("己"),
        reply(&(text.clone() + "多")),
        end(true),
    ]);
    check(
        history,
        true,
        &[("乙", "乙"), ("丙", "丙"), ("丁", "丁"), ("己", &text)],
    )
    .await;
}

#[tokio::test]
async fn a_refused_proposal_cannot_restore_an_earlier_draft() {
    let [call, _] = tool();
    check(
        vec![
            begin("审批"),
            reply("初估"),
            call,
            Action::Propose {
                call: "count".into(),
                summary: "更新".into(),
                version: "v1".into(),
                expires: 100,
            },
            Action::Decide {
                proposal: 4,
                approve: false,
                version: "v1".into(),
                now: 10,
            },
            end(true),
        ],
        true,
        &[],
    )
    .await;
}

#[tokio::test]
async fn newer_answer_replaces_the_first_even_without_tools() {
    check(
        vec![begin("编号"), reply("甲"), reply("乙"), end(true)],
        true,
        &[("编号", "乙")],
    )
    .await;
}

#[tokio::test]
async fn an_approved_result_still_needs_a_final_answer() {
    for with_answer in [false, true] {
        let [call, _] = tool();
        let mut history = vec![
            begin("更新"),
            reply("初估"),
            call,
            Action::Propose {
                call: "count".into(),
                summary: "写入".into(),
                version: "v1".into(),
                expires: 100,
            },
            Action::Decide {
                proposal: 4,
                approve: true,
                version: "v1".into(),
                now: 1,
            },
            Action::Result {
                call: "count".into(),
                content: "内部结果".into(),
                failed: false,
            },
        ];
        if with_answer {
            history.push(reply("已确认"));
        }
        history.push(end(true));
        let expected = if with_answer {
            &[("更新", "已确认")][..]
        } else {
            &[]
        };
        check(history, true, expected).await;
    }
}

#[tokio::test]
async fn a_rename_and_recovery_do_not_promote_an_unfinished_reply() {
    check(
        vec![
            begin("先前"),
            reply("保留"),
            end(true),
            Action::Rename {
                expected: 3,
                name: "内部标题".into(),
            },
            begin("新任务"),
            reply("未完成"),
        ],
        true,
        &[("先前", "保留")],
    )
    .await;
}
