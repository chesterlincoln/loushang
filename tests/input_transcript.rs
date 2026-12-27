//! Verify the actual next request after a task changed scope.
use loushang::{
    agent::Exit,
    ai::{self, Message},
    harness::{
        Action, Binding, SessionDirectory,
        governance::{Run, Start, Turn},
        inputs::{Change, Lane, Request},
    },
};
#[path = "../examples/excerpts/desk.rs"]
mod desk;
use desk::{Desk, Offline};
use std::{os::unix::fs::PermissionsExt, time::Duration};

fn reply(text: &str) -> Action {
    Action::Assistant {
        text: text.into(),
        calls: vec![],
    }
}
fn done() -> Action {
    Action::Finish {
        success: true,
        reason: "ok".into(),
    }
}
#[tokio::test]
async fn an_amended_task_cannot_be_represented_by_its_original_question_alone() {
    for (history, answered) in [(true, true), (true, false), (false, true)] {
        let model = ai::Catalog::from_json(include_str!("../data/lab.json"))
            .unwrap()
            .resolve("lab/writer")
            .unwrap()
            .clone();
        let home = tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(0o700))
            .tempdir()
            .unwrap();
        let binding = Binding {
            session: "reports".into(),
            workspace: "library".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        };
        let mut s = SessionDirectory::scan(home.path())
            .unwrap()
            .create(binding.clone())
            .unwrap();
        s.create_inputs().unwrap();
        for n in 1..=5 {
            s.apply(
                &format!("q{n}"),
                Action::Begin {
                    prompt: format!("question {n}"),
                },
            )
            .unwrap();
            s.apply(&format!("a{n}"), reply(&format!("answer {n}")))
                .unwrap();
            s.apply(&format!("end{n}"), done()).unwrap();
        }
        s.apply(
            "start",
            Action::Begin {
                prompt: "统计全部".into(),
            },
        )
        .unwrap();
        let correction = Request {
            id: "scope".into(),
            operator: "user".into(),
            change: Change::Submit {
                lane: Lane::Steering,
                text: "只统计分馆".into(),
                configuration: "local".into(),
            },
        };
        let view = s.inputs().unwrap();
        s.change_inputs(&view, correction.clone()).unwrap();
        s.apply("draft", reply("初稿")).unwrap();
        let view = s.inputs().unwrap();
        let mark = view.checkpoint();
        assert_eq!(s.commit_input(&view, &correction), Ok(18));
        if answered {
            s.apply("amended", reply("分馆共计十家")).unwrap();
        }
        s.apply("end", done()).unwrap();
        let original = s.since(0).unwrap().to_vec();
        drop(s);
        let directory = SessionDirectory::scan(home.path()).unwrap();
        let item = directory.summary(&binding.session).unwrap();
        assert_eq!(item.binding(), &binding);
        let selected = directory.prepare_resume(&item).unwrap();
        assert_eq!(selected.snapshot().since(0).unwrap(), original);
        let mut resumed = selected.resume_at_inputs(&mark).unwrap();
        let observer = Offline::default();
        let mut turn = Turn::new(model);
        turn.include_history = history;
        turn.options = ai::CallOptions::with_adapter(observer.clone());
        let mut run = Run {
            session: &mut resumed,
            product: &mut Desk,
            ui: &mut Desk,
            approval_timeout: Duration::from_secs(30),
        };
        let Start::Finished(report) = run.start("next", "继续", turn).await.unwrap() else {
            panic!("expected a new task");
        };
        assert_eq!(report.exit, Exit::Complete);
        let mut expected = Vec::new();
        if history {
            for n in 2..=5 {
                expected.push(Message::User(format!("question {n}")));
                expected.push(Message::AssistantText(format!("answer {n}")));
            }
        }
        expected.push(Message::User("继续".into()));
        assert_eq!(observer.requests().unwrap(), [expected]);
        assert!(resumed.since(0).unwrap().starts_with(&original));
    }
}
