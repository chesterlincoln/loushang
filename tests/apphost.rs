use loushang::apphost::*;

#[tokio::test]
async fn observer_cannot_mutate_and_takeover_invalidates_the_offer() {
    let (_dir, host) = fixture();
    let a = host.take_control().unwrap();
    let observer = host.observer();
    assert_eq!(observer.send("op", "edit"), Err(Error::Denied));
    assert_eq!(a.send("op", "edit"), Ok(true));
    wait(&observer, true).await;
    let view = observer.view(0).unwrap();
    let Phase::Pending(id) = view.phase else {
        panic!()
    };
    assert!(!view.owner);
    assert_eq!(observer.approve(id, true), Err(Error::Denied));
    assert_eq!(observer.cancel(), Err(Error::Denied));
    let b = host.take_control().unwrap();
    assert_eq!(a.approve(id, true), Err(Error::Denied));
    assert_eq!(a.send("old", "stale"), Err(Error::Denied));
    assert_eq!(a.cancel(), Err(Error::Denied));
    assert_eq!(b.send("early", "new"), Err(Error::Busy));
    assert_eq!(b.approve(id, true), Err(Error::Stale));
    wait(&b, false).await;
    let next = b.view(view.cursor).unwrap();
    assert!(!next.lines.is_empty());
    assert_eq!(next.lines.last().unwrap().sequence, next.cursor);
    assert!(next.lines.iter().any(|l| l.kind == "stop"));
    assert!(next.lines.iter().all(|l| l.sequence > view.cursor));
    assert!(next.preview.is_none());
    assert!(b.view(next.cursor + 1).is_err());
    host.shutdown().await.unwrap();
    assert_eq!(b.send("again", "hello"), Err(Error::Closed));
}
#[tokio::test]
async fn idempotent_inputs_and_refusal_are_not_reissued() {
    let (_dir, host) = fixture();
    let c = host.take_control().unwrap();
    assert!(c.send("first", "repair").unwrap());
    assert_eq!(c.send("second", "later"), Err(Error::Busy));
    assert!(!c.send("first", "repair").unwrap());
    assert_eq!(c.send("first", "other"), Err(Error::Conflict));
    wait(&c, true).await;
    let Phase::Pending(id) = c.view(0).unwrap().phase else {
        panic!()
    };
    assert!(c.approve(id, false).unwrap());
    wait(&c, false).await;
    let before = c.view(0).unwrap();
    assert_eq!(
        before.lines.iter().filter(|l| l.kind == "decision").count(),
        1
    );
    assert!(!c.approve(id, false).unwrap());
    assert_eq!(c.approve(id, true), Err(Error::Conflict));
    assert!(!c.send("first", "repair").unwrap());
    assert!(c.view(before.cursor).unwrap().lines.is_empty());
    assert!(c.send("second", "later").unwrap());
    wait(&c, true).await;
    let Phase::Pending(pending) = c.view(0).unwrap().phase else {
        panic!()
    };
    c.cancel().unwrap();
    assert_eq!(c.approve(pending, true), Err(Error::Stale));
    wait(&c, false).await;
    let cancelled = c.view(pending).unwrap();
    assert_eq!(cancelled.phase, Phase::Idle);
    assert_eq!(cancelled.lines.len(), 1);
    assert_eq!(cancelled.lines[0].kind, "stop");
    assert_eq!(cancelled.cursor, pending + 1);
    assert!(c.send("third", "retry").unwrap());
    host.shutdown().await.unwrap();
}

#[tokio::test]
async fn one_authorized_effect_despite_repeated_delivery() {
    let (_dir, host) = fixture();
    let c = host.take_control().unwrap();
    assert!(c.send("op", "please edit").unwrap());
    wait(&c, true).await;
    let Phase::Pending(id) = c.view(0).unwrap().phase else {
        panic!()
    };
    assert!(c.approve(id, true).unwrap());
    wait(&c, false).await;
    let cursor = c.view(0).unwrap().cursor;
    assert!(!c.approve(id, true).unwrap());
    assert!(!c.send("op", "please edit").unwrap());
    assert!(c.view(cursor).unwrap().lines.is_empty());
    let all = c.view(0).unwrap();
    assert_eq!(
        all.lines
            .iter()
            .filter(|l| l.kind == "decision" && l.text == "已批准")
            .count(),
        1
    );
    host.shutdown().await.unwrap();
}
use loushang::{
    agent::Failure,
    ai::{self, Cancellation, Tool, ToolCall},
    harness::{
        Binding, Session,
        governance::{Outcome, Product, Request, Turn},
    },
};
use serde_json::{Value, json};
use std::sync::Arc;
use std::{os::unix::fs::PermissionsExt, time::Duration};
use tokio::sync::Notify;
#[derive(Default)]
struct Gate {
    count: std::sync::atomic::AtomicUsize,
    started: Notify,
    release: Notify,
    finished: Notify,
}
struct Notes(Option<Arc<Gate>>);
#[async_trait::async_trait]
impl Product for Notes {
    fn instructions(&self) -> String {
        "Save".into()
    }
    fn revision(&self) -> String {
        "notes.v1".into()
    }
    fn tools(&self) -> Vec<Tool> {
        vec![Tool {
            name: "save".into(),
            description: "save".into(),
            parameters: json!({"type":"object"}),
        }]
    }
    fn inspect(&self, _: &ToolCall) -> Request {
        Request::Approval {
            summary: "save note".into(),
            version: "notes-v1".into(),
        }
    }
    async fn perform(
        &mut self,
        _: &ToolCall,
        _: &str,
        _: &Cancellation,
    ) -> Result<Outcome, Failure> {
        if let Some(g) = &self.0 {
            g.count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            g.started.notify_one();
            g.release.notified().await;
            g.finished.notify_one();
        }
        Ok(Outcome {
            failed: false,
            content: "saved".into(),
        })
    }
}
struct Model;
#[async_trait::async_trait]
impl ai::Adapter for Model {
    fn prepare(&self, r: ai::Request<'_>) -> Result<Value, ai::CallError> {
        Ok(match r.context.messages.last() {
            Some(ai::Message::Tool { content, .. }) => json!(content),
            _ => Value::Null,
        })
    }
    async fn send(&self, v: &Value, out: &ai::Output) -> Result<(), ai::CallError> {
        if let Some(text) = v.as_str() {
            out.emit(ai::Part::Text(text.into())).await?;
            out.emit(ai::Part::End(ai::Stop::Complete)).await
        } else {
            out.emit(ai::Part::ToolStart {
                index: 0,
                id: uuid::Uuid::new_v4().to_string(),
                name: "save".into(),
            })
            .await?;
            out.emit(ai::Part::Arguments {
                index: 0,
                fragment: "{}".into(),
            })
            .await?;
            out.emit(ai::Part::End(ai::Stop::ToolUse)).await
        }
    }
}
fn fixture() -> (tempfile::TempDir, App) {
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let app = open(dir.path());
    (dir, app)
}
fn open(dir: &std::path::Path) -> App {
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let log = Session::open(
        dir,
        Binding {
            session: "demo".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Model);
    App::open(log, Notes(None), turn).unwrap()
}
async fn wait(c: &Client, pending: bool) {
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let phase = c.view(0).unwrap().phase;
            if (pending && matches!(phase, Phase::Pending(_))) || (!pending && phase == Phase::Idle)
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn completed_operation_and_decision_survive_restart() {
    let (dir, host) = fixture();
    let client = host.take_control().unwrap();
    client.send("again", "save").unwrap();
    wait(&client, true).await;
    let Phase::Pending(n) = client.view(0).unwrap().phase else {
        panic!()
    };
    client.approve(n, true).unwrap();
    wait(&client, false).await;
    host.shutdown().await.unwrap();
    let reopened = open(dir.path());
    let owner = reopened.take_control().unwrap();
    assert!(!owner.send("again", "save").unwrap());
    assert!(!owner.approve(n, true).unwrap());
    let v = owner.view(0).unwrap();
    assert_eq!(
        v.lines
            .iter()
            .filter(|l| l.kind == "result" && l.text == "saved")
            .count(),
        1
    );
    assert_eq!(v.phase, Phase::Idle);
    reopened.shutdown().await.unwrap();
}

#[tokio::test]
async fn fault_blocks_new_work_and_shutdown_waits_for_lock_release() {
    let (dir, host) = fixture();
    let owner = host.take_control().unwrap();
    let path = dir.path().join("demo.json");
    let backup = dir.path().join("saved");
    std::fs::rename(&path, &backup).unwrap();
    std::fs::create_dir(&path).unwrap();
    owner.send("bad", "save").unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        while owner.view(0).unwrap().phase != Phase::Fault {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(owner.send("other", "save"), Err(Error::Busy));
    assert_eq!(owner.resolve("retry"), Err(Error::Stale));
    host.shutdown().await.unwrap();
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&backup, &path).unwrap();
    let next = open(dir.path());
    let c = next.take_control().unwrap();
    c.send("second", "save").unwrap();
    wait(&c, true).await;
    next.shutdown().await.unwrap();
    assert_eq!(c.cancel(), Err(Error::Closed));
    let recovered = open(dir.path());
    assert_eq!(recovered.observer().view(0).unwrap().phase, Phase::Idle);
    recovered.shutdown().await.unwrap();
}

#[tokio::test]
async fn unresolved_owner_can_annotate_once_but_cannot_certify_an_outcome() {
    use loushang::harness::Action;
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let mut s = Session::open(
        dir.path(),
        Binding {
            session: "demo".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    s.apply(
        "1",
        Action::Begin {
            prompt: "save".into(),
        },
    )
    .unwrap();
    s.apply(
        "2",
        Action::Assistant {
            text: "".into(),
            calls: vec!["save".into()],
        },
    )
    .unwrap();
    s.apply(
        "3",
        Action::Propose {
            call: "save".into(),
            summary: "note".into(),
            version: "v".into(),
            expires: 5,
        },
    )
    .unwrap();
    s.apply(
        "4",
        Action::Decide {
            proposal: 3,
            approve: true,
            version: "v".into(),
            now: 4,
        },
    )
    .unwrap();
    let binding = s.binding().clone();
    let executor = s.take_execution().unwrap();
    drop(s);
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    assert_eq!(c.view(0).unwrap().phase, Phase::Unresolved);
    assert!(!c.approve(3, true).unwrap());
    assert_eq!(c.send("new", "work"), Err(Error::Busy));
    assert_eq!(app.observer().resolve("ok"), Err(Error::Denied));
    assert_eq!(c.resolve(""), Err(Error::Invalid));
    let replacement = app.take_control().unwrap();
    assert_eq!(c.resolve("late"), Err(Error::Denied));
    let c = replacement;
    assert!(!c.view(0).unwrap().note_recorded);
    c.resolve("checked").unwrap();
    assert_eq!(c.send("new", "work"), Err(Error::Busy));
    assert!(!c.approve(3, true).unwrap());
    assert_eq!(c.resolve("checked"), Err(Error::Stale));
    let v = c.view(0).unwrap();
    assert_eq!(v.phase, Phase::Unresolved);
    assert!(c.view(v.cursor).unwrap().note_recorded);
    assert_eq!(v.lines.iter().filter(|l| l.kind == "note").count(), 1);
    app.shutdown().await.unwrap();
    // A client that lost the acknowledgement must only discover the existing record.
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    assert_eq!(c.resolve("checked"), Err(Error::Stale));
    assert_eq!(c.view(0).unwrap().phase, Phase::Unresolved);
    assert!(c.view(0).unwrap().note_recorded);
    assert_eq!(c.send("new", "work"), Err(Error::Busy));
    assert_eq!(
        c.view(0)
            .unwrap()
            .lines
            .iter()
            .filter(|l| l.kind == "note" && l.text == "checked")
            .count(),
        1
    );
    app.shutdown().await.unwrap();
    assert_eq!(c.resolve("old generation"), Err(Error::Closed));
    let mut s = Session::open(dir.path(), binding).unwrap();
    let proof = executor.confirm(loushang::harness::Disposition::NotStarted);
    s.reconcile("original", &proof).unwrap();
    drop(s);
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    let view = c.view(v.cursor).unwrap();
    assert_eq!(view.phase, Phase::Idle);
    assert!(!view.note_recorded);
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].kind, "settled");
    assert!(view.lines[0].text.contains("未启动"));
    assert_eq!(view.work.stage, loushang::harness::work::Stage::Open);
    assert_eq!(c.resolve("late"), Err(Error::Stale));
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn explicit_shutdown_and_drop_keep_session_locked_through_cleanup() {
    for explicit in [true, false] {
        let (dir, first) = fixture();
        first.shutdown().await.unwrap();
        let model = ai::Catalog::builtin()
            .unwrap()
            .resolve("deepseek:deepseek-v4-pro")
            .unwrap()
            .clone();
        let b = Binding {
            session: "gate".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        };
        let enter = || Session::open(dir.path(), b.clone());
        let gate = Arc::new(Gate::default());
        let mut turn = Turn::new(model);
        turn.options = ai::CallOptions::with_adapter(Model);
        let app = App::open(enter().unwrap(), Notes(Some(gate.clone())), turn).unwrap();
        let c = app.take_control().unwrap();
        c.send("one", "save").unwrap();
        wait(&c, true).await;
        let Phase::Pending(n) = c.view(0).unwrap().phase else {
            panic!()
        };
        c.approve(n, true).unwrap();
        tokio::time::timeout(Duration::from_secs(2), gate.started.notified())
            .await
            .unwrap();
        let task = if explicit {
            Some(tokio::spawn(app.shutdown()))
        } else {
            drop(app);
            None
        };
        tokio::task::yield_now().await;
        if let Some(t) = &task {
            assert!(!t.is_finished())
        }
        assert!(!c.view(0).unwrap().owner);
        assert_eq!(c.send("two", "save"), Err(Error::Closed));
        assert!(matches!(enter(), Err(loushang::harness::Error::Busy)));
        gate.release.notify_one();
        tokio::time::timeout(Duration::from_secs(2), gate.finished.notified())
            .await
            .unwrap();
        if let Some(t) = task {
            t.await.unwrap().unwrap()
        }
        tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match enter() {
                    Ok(s) => {
                        assert_eq!(s.state(), &loushang::harness::State::Idle);
                        break;
                    }
                    Err(loushang::harness::Error::Busy) => tokio::task::yield_now().await,
                    Err(e) => panic!("{e:?}"),
                }
            }
        })
        .await
        .unwrap();
    }
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn concurrent_delivery_has_one_effect() {
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let model = ai::Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    let session = Session::open(
        dir.path(),
        Binding {
            session: "demo".into(),
            workspace: "notes".into(),
            product: "notes".into(),
            model: model.id().to_string(),
        },
    )
    .unwrap();
    let gate = Arc::new(Gate::default());
    let mut turn = Turn::new(model);
    turn.options = ai::CallOptions::with_adapter(Model);
    let app = App::open(session, Notes(Some(gate.clone())), turn).unwrap();
    let c = app.take_control().unwrap();
    let send = || {
        let a = c.clone();
        tokio::spawn(async move { a.send("race", "save").unwrap() })
    };
    let (a, b) = tokio::join!(send(), send());
    let mut accepted: [bool; 2] = [a.unwrap(), b.unwrap()];
    accepted.sort();
    assert_eq!(accepted, [false, true]);
    wait(&c, true).await;
    let Phase::Pending(n) = c.view(0).unwrap().phase else {
        panic!()
    };
    let approve = || {
        let a = c.clone();
        tokio::spawn(async move { a.approve(n, true).unwrap() })
    };
    let (a, b) = tokio::join!(approve(), approve());
    let mut accepted: [bool; 2] = [a.unwrap(), b.unwrap()];
    accepted.sort();
    assert_eq!(accepted, [false, true]);
    tokio::time::timeout(Duration::from_secs(2), gate.started.notified())
        .await
        .unwrap();
    assert!(!c.send("race", "save").unwrap());
    assert!(!c.approve(n, true).unwrap());
    gate.release.notify_one();
    wait(&c, false).await;
    app.shutdown().await.unwrap();
    let app = open(dir.path());
    let c = app.take_control().unwrap();
    assert!(!c.send("race", "save").unwrap());
    assert!(!c.approve(n, true).unwrap());
    let v = c.view(0).unwrap();
    for kind in ["decision", "result"] {
        assert_eq!(v.lines.iter().filter(|l| l.kind == kind).count(), 1)
    }
    assert_eq!(gate.count.load(std::sync::atomic::Ordering::SeqCst), 1);
    app.shutdown().await.unwrap();
}

#[tokio::test]
async fn reopening_projects_the_title_as_metadata_without_accepting_input() {
    let (dir, host) = fixture();
    host.shutdown().await.unwrap();
    let index = loushang::harness::SessionDirectory::scan(dir.path()).unwrap();
    let original = index.summary("demo").unwrap();
    let mut session = Session::open(dir.path(), original.binding().clone()).unwrap();
    let receipt = session
        .rename("name/1", original.revision(), "  <笔记>  ")
        .unwrap();
    drop(session);
    let reopened = open(dir.path());
    let observer = reopened.observer();
    let view = observer.view(original.revision()).unwrap();
    assert_eq!(view.phase, Phase::Idle);
    assert_eq!(view.cursor, receipt.sequence);
    assert_eq!(view.lines.len(), 1);
    assert_eq!(view.lines[0].kind, "title");
    assert_eq!(view.lines[0].text, "<笔记>");
    assert!(view.preview.is_none());
    assert!(observer.view(receipt.sequence).unwrap().lines.is_empty());
    reopened.shutdown().await.unwrap();
}
